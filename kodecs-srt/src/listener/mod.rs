mod input;
mod session;
mod statistics;

use std::{
	collections::HashMap,
	fmt::Debug,
	hash::{BuildHasher, RandomState},
	net::SocketAddr,
	time::Duration,
};

use kio::clock::Instant;

use crate::{
	packet::*,
	protocol::{
		pending_connection::listen::{Listen, induction_response},
		time::Timer,
	},
	settings::ConnInitSettings,
};

use session::*;

pub use input::*;
pub use statistics::*;

/// How long a SYN cookie stays valid: the bucket it was minted in and the next one.
const COOKIE_BUCKET: Duration = Duration::from_secs(60);

/// The RTT a session starts with, libsrt's initial estimate: a session opened from a stateless
/// cookie never timed its induction.
const HANDSHAKE_RTT: Duration = Duration::from_millis(100);

/// Accepts many SRT callers on one socket, demultiplexing them by remote address.
///
/// Inductions are answered statelessly with a keyed SYN cookie, so a session exists only for
/// a caller that proved it receives at its address by echoing the cookie in its conclusion.
/// Every session is dropped once its peer has been silent for the peer idle timeout, so the
/// session table is bounded by the callers that answer, not by the packets anyone sends.
#[derive(Debug)]
pub struct MultiplexListener {
	start_time: Instant,
	local_address: SocketAddr,
	settings: ConnInitSettings,
	/// The key SYN cookies are hashed with, random per listener.
	cookie_key: RandomState,
	sessions: HashMap<SocketAddr, Session>,
	next_generation: u64,
	stats: ListenerStatistics,
	stats_timer: Timer,
}

#[derive(Debug)]
struct Session {
	local_sockid: SocketId,
	conclusion: (SocketId, SeqNumber, i32),
	id: SessionId,
	state: SessionState,
	/// When the peer last sent a packet.
	last_seen: Instant,
}

impl MultiplexListener {
	pub fn new(now: Instant, local_address: SocketAddr, settings: ConnInitSettings) -> Self {
		Self {
			start_time: now,
			local_address,
			settings,
			cookie_key: RandomState::new(),
			sessions: Default::default(),
			next_generation: 0,
			stats: Default::default(),
			stats_timer: Timer::new(now, Duration::from_secs(1)),
		}
	}

	pub fn handle_input(&mut self, now: Instant, input: Input) -> Action<'_> {
		match input {
			Input::Packet(packet) => self.handle_input_packet(now, packet),
			Input::AccessResponse(response) => self.handle_input_access_response(now, response),
			Input::Timer => self.handle_timer(now),
			Input::Success(result_of) => self.handle_success(now, result_of),
			Input::Failure(result_of) => self.handle_failure(now, result_of),
		}
	}

	fn handle_input_packet(&mut self, now: Instant, packet: ReceivePacketResult) -> Action<'_> {
		match packet {
			Ok(packet) => self.handle_packet(now, packet),
			Err(error) => self.handle_packet_receive_error(now, error),
		}
	}

	fn handle_input_access_response(
		&mut self,
		now: Instant,
		response: Option<(SessionId, AccessControlResponse)>,
	) -> Action<'_> {
		match response {
			Some((session_id, response)) => self.handle_access_control_response(now, session_id, response),
			None => self.handle_close(),
		}
	}

	fn handle_packet(&mut self, now: Instant, packet: (Packet, SocketAddr)) -> Action<'_> {
		self.stats.rx_packets += 1;
		let from = packet.1;
		self.expire_session(from, now);
		if let Some(session) = self.sessions.get_mut(&from) {
			let handshake = packet.0.control().and_then(|control| match &control.control_type {
				ControlTypes::Handshake(hs) => Some(hs),
				_ => None,
			});
			let retry = handshake.is_some_and(|hs| {
				hs.shake_type == ShakeType::Conclusion
					&& (hs.socket_id, hs.init_seq_num, hs.syn_cookie) == session.conclusion
			});
			let fresh_handshake =
				handshake.is_some_and(|hs| matches!(hs.shake_type, ShakeType::Induction | ShakeType::Conclusion));
			if retry || !fresh_handshake {
				if retry || packet.0.dest_sockid() == session.local_sockid {
					session.last_seen = now;
					return session.state.handle_packet(now, session.id, packet);
				}
				self.stats.rx_unsolicited += 1;
				return Action::WaitForInput;
			}
		}

		// Without a session, only a handshake means anything: an induction is answered
		// without keeping state, and a conclusion opens a session if it echoes a cookie.
		let (packet, from) = packet;
		let Packet::Control(ControlPacket {
			timestamp,
			dest_sockid,
			control_type: ControlTypes::Handshake(shake),
		}) = packet
		else {
			self.stats.rx_unsolicited += 1;
			return Action::WaitForInput;
		};

		match shake.shake_type {
			ShakeType::Induction => {
				let cookie = self.cookie(from, self.bucket(now));
				Action::SendPacket((induction_response(&self.settings, timestamp, shake, cookie), from))
			}
			ShakeType::Conclusion => {
				let bucket = self.bucket(now);
				let Some(cookie) = [bucket, bucket.saturating_sub(1)]
					.into_iter()
					.map(|bucket| self.cookie(from, bucket))
					.find(|cookie| *cookie == shake.syn_cookie)
				else {
					self.stats.rx_unsolicited += 1;
					return Action::WaitForInput;
				};

				// The conclusion repeats what the induction carried, so its response can be
				// rebuilt for a caller that retransmits its induction.
				let induction = HandshakeControlInfo {
					shake_type: ShakeType::Induction,
					info: HandshakeVsInfo::V5(HsV5Info::default()),
					..shake.clone()
				};
				let settings = self.settings.copy_randomize();
				let local_sockid = settings.local_sockid;
				let listen = Listen::concluding(
					settings,
					true,
					from,
					cookie,
					induction_response(&self.settings, timestamp, induction, cookie),
					now.saturating_sub(HANDSHAKE_RTT),
				);
				let conclusion = (shake.socket_id, shake.init_seq_num, shake.syn_cookie);
				let packet = Packet::Control(ControlPacket {
					timestamp,
					dest_sockid,
					control_type: ControlTypes::Handshake(shake),
				});
				let session_id = SessionId(from, self.next_generation);
				self.next_generation = self
					.next_generation
					.checked_add(1)
					.expect("session generations exhausted");
				let mut session = Session {
					local_sockid,
					conclusion,
					id: session_id,
					state: SessionState::new_pending(listen),
					last_seen: now,
				};
				let action = session.state.handle_packet(now, session_id, (packet, from));
				self.sessions.insert(from, session);
				action
			}
			_ => {
				self.stats.rx_unsolicited += 1;
				Action::WaitForInput
			}
		}
	}

	/// The cookie bucket `now` falls in.
	fn bucket(&self, now: Instant) -> u64 {
		now.saturating_duration_since(self.start_time).as_secs() / COOKIE_BUCKET.as_secs()
	}

	/// The SYN cookie for a caller at `from` in `bucket`, which only this listener can mint.
	fn cookie(&self, from: SocketAddr, bucket: u64) -> i32 {
		// Truncating to the handshake's 32-bit field keeps 32 bits of the keyed hash.
		// A cookie for a previous route cannot displace its replacement.
		let previous = self.sessions.get(&from).map(|session| session.id);
		self.cookie_key.hash_one((from, bucket, previous)) as i32
	}

	fn handle_packet_receive_error(&mut self, now: Instant, error: ReceivePacketError) -> Action<'_> {
		self.warn(now, "packet", &error);

		use ReceivePacketError::*;
		match error {
			Parse(_) => self.stats.rx_parse_errors += 1,
			Io(_) => self.stats.rx_io_errors += 1,
		}

		Action::WaitForInput
	}

	fn expire_session(&mut self, from: SocketAddr, now: Instant) {
		if let std::collections::hash_map::Entry::Occupied(entry) = self.sessions.entry(from)
			&& now.saturating_duration_since(entry.get().last_seen) >= self.settings.peer_idle_timeout
		{
			entry.remove();
		}
	}

	fn session(&mut self, id: SessionId, now: Instant) -> Option<&mut Session> {
		self.expire_session(id.0, now);
		self.sessions.get_mut(&id.0).filter(|session| session.id == id)
	}

	fn handle_access_control_response(
		&mut self,
		now: Instant,
		session_id: SessionId,
		response: AccessControlResponse,
	) -> Action<'_> {
		match self.session(session_id, now) {
			Some(session) => {
				let mut action = session.state.handle_access_control_response(now, session_id, response);
				if let Action::OpenConnection(_, opened) = &mut action {
					opened.1.settings.peer_last_seen = session.last_seen;
				}
				action
			}
			None => Action::WaitForInput,
		}
	}

	fn handle_timer(&mut self, now: Instant) -> Action<'_> {
		// A peer silent this long is gone, whatever state its session is in; an open
		// connection closes itself on the same timeout.
		let timeout = self.settings.peer_idle_timeout;
		self.sessions
			.retain(|_, session| now.saturating_duration_since(session.last_seen) < timeout);

		if self.stats_timer.check_expired(now).is_some() {
			Action::UpdateStatistics(&self.stats)
		} else {
			// TODO: create an action that returns an action with an Iterator that ticks time forward
			//  for all the sessions, yielding the results to the I/O loop
			Action::WaitForInput
		}
	}

	fn handle_success(&mut self, now: Instant, result_of: ResultOf) -> Action<'_> {
		use ResultOf::*;
		match result_of {
			SendPacket(_) => {
				self.stats.tx_packets += 1;
			}
			RequestAccess(_) => {
				self.stats.cx_inbound += 1;
			}
			RejectConnection(session_id) => {
				self.stats.cx_rejected += 1;
				if self.session(session_id, now).is_some() {
					self.sessions.remove(&session_id.0);
				}
			}
			OpenConnection(id) => {
				if let Some(session) = self.session(id, now)
					&& matches!(session.state, SessionState::Opening)
				{
					session.state = SessionState::Open;
					self.stats.cx_opened += 1;
				}
			}
			DelegatePacket(_) => {
				self.stats.delegated_packets += 1;
			}
			DropConnection(session_id) => {
				self.stats.cx_dropped += 1;
				if self.session(session_id, now).is_some() {
					self.sessions.remove(&session_id.0);
				}
			}
			UpdateStatistics => {}
		}
		Action::WaitForInput
	}

	fn handle_failure(&mut self, now: Instant, result_of: ResultOf) -> Action<'_> {
		self.warn(now, "failure", &result_of);

		use ResultOf::*;
		match result_of {
			RequestAccess(id) => {
				if self
					.session(id, now)
					.is_some_and(|s| matches!(s.state, SessionState::Pending(_)))
				{
					self.sessions.remove(&id.0);
				}
				Action::WaitForInput
			}
			OpenConnection(id) => {
				if let Some(session) = self.session(id, now)
					&& matches!(session.state, SessionState::Opening)
				{
					session.state = SessionState::Dropping;
					return Action::DropConnection(id);
				}
				Action::WaitForInput
			}
			DelegatePacket(id) if self.session(id, now).is_some() => Action::DropConnection(id),
			// TODO: stats? anything else?
			_ => Action::WaitForInput,
		}
	}

	fn handle_close(&mut self) -> Action<'_> {
		Action::Close
	}

	fn warn(&self, now: Instant, tag: &str, debug: &impl Debug) {
		log::warn!(
			"{:?}|listen:{}|{} - {:?}",
			TimeSpan::from_interval(self.start_time, now),
			self.local_address.port(),
			tag,
			debug
		);
	}
}

#[cfg(test)]
mod test {
	use assert_matches::assert_matches;
	use std::{
		net::{IpAddr, Ipv4Addr},
		time::Duration,
	};

	use crate::options::{KeySize, PacketCount, PacketSize, SrtVersion};

	use super::*;

	fn conn_addr() -> SocketAddr {
		SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 8765)
	}

	fn start() -> Instant {
		Instant::ZERO.saturating_add(Duration::from_secs(1))
	}

	fn listener() -> MultiplexListener {
		MultiplexListener::new(start(), "127.0.0.1:2000".parse().unwrap(), ConnInitSettings::default())
	}

	fn test_induction() -> HandshakeControlInfo {
		HandshakeControlInfo {
			init_seq_num: SeqNumber(12),
			max_packet_size: PacketSize(1316),
			max_flow_size: PacketCount(256_000),
			shake_type: ShakeType::Induction,
			socket_id: SocketId(15),
			syn_cookie: 0,
			peer_addr: IpAddr::from([127, 0, 0, 1]),
			info: HandshakeVsInfo::V5(HsV5Info::default()),
		}
	}

	fn test_conclusion(syn_cookie: i32) -> HandshakeControlInfo {
		HandshakeControlInfo {
			init_seq_num: SeqNumber(12),
			max_packet_size: PacketSize(1316),
			max_flow_size: PacketCount(256_000),
			shake_type: ShakeType::Conclusion,
			socket_id: SocketId(15),
			syn_cookie,
			peer_addr: IpAddr::from([127, 0, 0, 1]),
			info: HandshakeVsInfo::V5(HsV5Info {
				key_size: KeySize::Unspecified,
				ext_km: None,
				ext_hs: Some(SrtControlPacket::HandshakeRequest(SrtHandshake {
					version: SrtVersion::CURRENT,
					flags: SrtShakeFlags::SUPPORTED,
					send_latency: Duration::from_secs(1),
					recv_latency: Duration::from_secs(2),
				})),
				sid: None,
				unsupported: None,
			}),
		}
	}

	fn session_id() -> SessionId {
		SessionId(conn_addr(), 0)
	}

	fn build_hs_pack(i: HandshakeControlInfo) -> Packet {
		Packet::Control(ControlPacket {
			timestamp: TimeStamp::from_micros(0),
			dest_sockid: SocketId(6),
			control_type: ControlTypes::Handshake(i),
		})
	}

	fn packet(listener: &mut MultiplexListener, now: Instant, packet: Packet) -> Action<'_> {
		listener.handle_input(now, Input::Packet(Ok((packet, conn_addr()))))
	}

	/// Send an induction at `now` and return the cookie the listener answers with.
	fn induce(listener: &mut MultiplexListener, now: Instant) -> i32 {
		let action = packet(listener, now, build_hs_pack(test_induction()));
		let Action::SendPacket((
			Packet::Control(ControlPacket {
				control_type: ControlTypes::Handshake(shake),
				..
			}),
			_,
		)) = action
		else {
			panic!("an induction is answered, got {action:?}");
		};
		shake.syn_cookie
	}

	#[test]
	fn connect() {
		let mut listener = listener();

		let cookie = induce(&mut listener, start());
		assert!(listener.sessions.is_empty(), "an induction keeps no state");

		let action = packet(&mut listener, start(), build_hs_pack(test_conclusion(cookie)));
		assert_matches!(action, Action::RequestAccess(_, _));

		let action = listener.handle_input(
			start(),
			Input::AccessResponse(Some((session_id(), AccessControlResponse::Accepted(None)))),
		);
		assert_matches!(action, Action::OpenConnection(_, _));

		use crate::listener::ResultOf::*;

		let action = listener.handle_input(start(), Input::Success(OpenConnection(session_id())));
		assert_matches!(action, Action::WaitForInput);

		let action = packet(&mut listener, start(), build_hs_pack(test_conclusion(cookie)));
		assert_matches!(action, Action::DelegatePacket(_, _));
	}

	#[test]
	fn failed_listener_actions_allow_a_new_handshake() {
		let now = start();
		let mut listener = listener();
		let cookie = induce(&mut listener, now);
		let conclusion = build_hs_pack(test_conclusion(cookie));
		let request = packet(&mut listener, now, conclusion.clone());
		let failed = NextInputContext::for_action(&request).input_from(Err::<(), _>(()));
		assert_eq!(listener.handle_input(now, failed), Action::WaitForInput);
		assert_matches!(
			packet(&mut listener, now, conclusion.clone()),
			Action::RequestAccess(_, _)
		);
		let open = listener.handle_input(
			now,
			Input::AccessResponse(Some((SessionId(conn_addr(), 1), AccessControlResponse::Accepted(None)))),
		);
		let failed = NextInputContext::for_action(&open).input_from(Err::<(), _>(()));
		let drop = listener.handle_input(now, failed);
		assert_matches!(drop, Action::DropConnection(_));
		let done = NextInputContext::for_action(&drop).input_from(Ok::<(), ()>(()));
		assert_eq!(listener.handle_input(now, done), Action::WaitForInput);
		assert_matches!(packet(&mut listener, now, conclusion), Action::RequestAccess(_, _));
	}

	#[test]
	fn reject() {
		let mut listener = listener();

		let cookie = induce(&mut listener, start());
		let action = packet(&mut listener, start(), build_hs_pack(test_conclusion(cookie)));
		assert_matches!(action, Action::RequestAccess(_, _));

		let action = listener.handle_input(
			start(),
			Input::AccessResponse(Some((
				session_id(),
				AccessControlResponse::Rejected(RejectReason::User(100)),
			))),
		);
		assert_matches!(action, Action::RejectConnection(_, Some((Packet::Control(_), _))));

		let action = packet(&mut listener, start(), build_hs_pack(test_conclusion(cookie)));
		assert_matches!(action, Action::RejectConnection(_, Some((Packet::Control(_), _))));

		let action = listener.handle_input(start(), Input::Success(ResultOf::RejectConnection(session_id())));
		assert_eq!(action, Action::WaitForInput);
	}

	/// A conclusion opens a session only by echoing a cookie the listener minted for its
	/// address, in its bucket or the one before.
	#[test]
	fn a_conclusion_needs_a_fresh_cookie() {
		let mut listener = listener();
		let cookie = induce(&mut listener, start());

		let action = packet(
			&mut listener,
			start(),
			build_hs_pack(test_conclusion(cookie.wrapping_add(1))),
		);
		assert_eq!(action, Action::WaitForInput);
		assert!(listener.sessions.is_empty());

		// Two buckets on, the cookie is stale.
		let stale = start().saturating_add(2 * COOKIE_BUCKET);
		let action = packet(&mut listener, stale, build_hs_pack(test_conclusion(cookie)));
		assert_eq!(action, Action::WaitForInput);
		assert!(listener.sessions.is_empty());

		// One bucket on, it still counts.
		let late = start().saturating_add(COOKIE_BUCKET);
		let action = packet(&mut listener, late, build_hs_pack(test_conclusion(cookie)));
		assert_matches!(action, Action::RequestAccess(_, _));
	}

	/// Packets from an address without a session that can't start one leave no state behind.
	#[test]
	fn unsolicited_packets_keep_no_state() {
		let mut listener = listener();

		let keepalive = Packet::Control(ControlPacket {
			timestamp: TimeStamp::from_micros(0),
			dest_sockid: SocketId(6),
			control_type: ControlTypes::KeepAlive,
		});
		assert_eq!(packet(&mut listener, start(), keepalive), Action::WaitForInput);
		assert!(listener.sessions.is_empty());
		assert_eq!(listener.stats.rx_unsolicited, 1);
	}

	/// A verdict that arrives once its address's session is open is ignored.
	#[test]
	fn a_late_verdict_for_an_open_session_is_ignored() {
		let mut listener = listener();
		let cookie = induce(&mut listener, start());
		packet(&mut listener, start(), build_hs_pack(test_conclusion(cookie)));
		let accepted = Input::AccessResponse(Some((session_id(), AccessControlResponse::Accepted(None))));
		let action = listener.handle_input(start(), accepted);
		assert_matches!(action, Action::OpenConnection(_, _));
		listener.handle_input(start(), Input::Success(ResultOf::OpenConnection(session_id())));

		for late in [
			AccessControlResponse::Accepted(None),
			AccessControlResponse::Rejected(RejectReason::User(100)),
			AccessControlResponse::Dropped,
		] {
			let action = listener.handle_input(start(), Input::AccessResponse(Some((session_id(), late))));
			assert_eq!(action, Action::WaitForInput);
		}
		let action = packet(&mut listener, start(), build_hs_pack(test_conclusion(cookie)));
		assert_matches!(action, Action::DelegatePacket(_, _));
	}

	#[test]
	fn a_restarted_caller_can_connect_before_the_previous_route_expires() {
		let now = start();
		let mut listener = listener();
		let cookie = induce(&mut listener, now);
		let first = build_hs_pack(test_conclusion(cookie));
		let Action::RequestAccess(old, _) = packet(&mut listener, now, first.clone()) else {
			panic!("first connection")
		};
		let cookie = induce(&mut listener, now);
		let mut restart = test_conclusion(cookie);
		restart.init_seq_num += 1;
		let restart = build_hs_pack(restart);
		let Action::RequestAccess(new, request) = packet(&mut listener, now, restart) else {
			panic!("new connection")
		};
		assert_ne!(new, old);
		assert_ne!(request.local_socket_id, listener.settings.local_sockid);
		assert_eq!(packet(&mut listener, now, first), Action::WaitForInput);
		assert_matches!(listener.handle_input(now, Input::AccessResponse(Some((new, AccessControlResponse::Accepted(None))))), Action::OpenConnection(id, _) if id == new);
	}

	/// Each session answers to its own socket id, so the listener's id, which any induction
	/// reveals, reaches no open connection.
	#[test]
	fn a_session_answers_only_to_its_own_socket_id() {
		let now = start();
		let mut listener = listener();
		let cookie = induce(&mut listener, now);
		packet(&mut listener, now, build_hs_pack(test_conclusion(cookie)));
		let Action::OpenConnection(id, opened) = listener.handle_input(
			now,
			Input::AccessResponse(Some((session_id(), AccessControlResponse::Accepted(None)))),
		) else {
			panic!("open");
		};
		let local = opened.1.settings.local_sockid;
		assert_ne!(local, listener.settings.local_sockid);
		listener.handle_input(now, Input::Success(ResultOf::OpenConnection(id)));
		let shutdown = |dest_sockid| {
			Packet::Control(ControlPacket {
				timestamp: TimeStamp::from_micros(0),
				dest_sockid,
				control_type: ControlTypes::Shutdown,
			})
		};
		let spoofed = shutdown(listener.settings.local_sockid);
		assert_eq!(packet(&mut listener, now, spoofed), Action::WaitForInput);
		assert_matches!(packet(&mut listener, now, shutdown(local)), Action::DelegatePacket(i, _) if i == id);
	}

	/// The handshake response advertises the latency both sides settle on, which is the one the
	/// connection runs with.
	#[test]
	fn the_response_advertises_the_negotiated_latency() {
		let now = start();
		let mut listener = listener();
		assert!(listener.settings.recv_latency < Duration::from_secs(1));
		assert!(listener.settings.send_latency < Duration::from_secs(2));
		let cookie = induce(&mut listener, now);
		packet(&mut listener, now, build_hs_pack(test_conclusion(cookie)));
		let Action::OpenConnection(_, opened) = listener.handle_input(
			now,
			Input::AccessResponse(Some((session_id(), AccessControlResponse::Accepted(None)))),
		) else {
			panic!("open");
		};
		let (Some((Packet::Control(response), _)), connection) = *opened else {
			panic!("a response");
		};
		let ControlTypes::Handshake(HandshakeControlInfo {
			info: HandshakeVsInfo::V5(HsV5Info {
				ext_hs: Some(SrtControlPacket::HandshakeResponse(hs)),
				..
			}),
			..
		}) = response.control_type
		else {
			panic!("an HSRSP");
		};
		// The caller asked to send with 1 s and receive with 2 s.
		assert_eq!(hs.recv_latency, Duration::from_secs(1));
		assert_eq!(hs.send_latency, Duration::from_secs(2));
		assert_eq!(connection.settings.recv_tsbpd_latency, hs.recv_latency);
		assert_eq!(connection.settings.send_tsbpd_latency, hs.send_latency);
	}

	#[test]
	fn successive_sessions_at_one_address_have_independent_handles() {
		let mut listener = listener();
		let cookie = induce(&mut listener, start());
		let conclusion = build_hs_pack(test_conclusion(cookie));
		let Action::RequestAccess(old, _) = packet(&mut listener, start(), conclusion.clone()) else {
			panic!("first session");
		};
		let deadline = start().saturating_add(listener.settings.peer_idle_timeout);
		let Action::RequestAccess(current, _) = packet(&mut listener, deadline, conclusion) else {
			panic!("new session");
		};
		assert_ne!(old, current);
		for input in [
			Input::AccessResponse(Some((old, AccessControlResponse::Accepted(None)))),
			Input::Success(ResultOf::OpenConnection(old)),
			Input::Failure(ResultOf::RequestAccess(old)),
			Input::Success(ResultOf::DropConnection(old)),
		] {
			assert_eq!(listener.handle_input(deadline, input), Action::WaitForInput);
		}
		assert_matches!(listener.handle_input(deadline, Input::AccessResponse(Some((current, AccessControlResponse::Accepted(None))))), Action::OpenConnection(id, _) if id == current);
	}

	/// A session whose peer goes silent for the idle timeout is dropped, in any state.
	#[test]
	fn silent_sessions_expire() {
		let mut listener = listener();
		let cookie = induce(&mut listener, start());
		packet(&mut listener, start(), build_hs_pack(test_conclusion(cookie)));
		assert_eq!(listener.sessions.len(), 1);

		let timeout = listener.settings.peer_idle_timeout;
		listener.handle_input(start().saturating_add(timeout / 2), Input::Timer);
		assert_eq!(listener.sessions.len(), 1, "still within the timeout");

		listener.handle_input(start().saturating_add(timeout), Input::Timer);
		assert!(listener.sessions.is_empty());
	}
}
