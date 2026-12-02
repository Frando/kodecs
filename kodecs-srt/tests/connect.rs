pub mod simulator;

use std::{cmp::min, net::SocketAddr, time::Duration};

use kio::clock::Instant;

use log::debug;
use rand::{SeedableRng, rngs::StdRng};
use rand_distr::{Bernoulli, Normal};

use kodecs_srt::{
	connection::{Connection, Input},
	listener::{self, AccessControlResponse, MultiplexListener},
	packet::*,
	protocol::pending_connection::{ConnectionResult, connect::Connect},
	settings::*,
};

use simulator::*;

const CONN_TICK_TIME: Duration = Duration::from_millis(100);

#[allow(clippy::large_enum_variant, reason = "a test")]
enum ConnectEntity {
	PendingL(MultiplexListener),
	PendingC(Connect, Instant),
	Done(Option<Connection>),
}

struct Conn {
	a: ConnectEntity,
	b: ConnectEntity,
	conn: NetworkSimulator,
	sim: RandomLossSimulation,
}

impl ConnectEntity {
	pub fn handle_packet(
		&mut self,
		packet: Packet,
		now: Instant,
		remote_sa: SocketAddr,
		conn: &mut NetworkSimulator,
		sim: &mut RandomLossSimulation,
	) {
		use ConnectionResult::*;
		let res = match self {
			ConnectEntity::PendingL(l) => {
				// Accept whatever asks, and hand the connection over once it opens.
				let mut input = listener::Input::Packet(Ok((packet, remote_sa)));
				let opened = loop {
					input = match l.handle_input(now, input) {
						listener::Action::SendPacket(pack) => {
							conn.send_lossy(sim, now, pack);
							break None;
						}
						listener::Action::RequestAccess(id, _) => {
							listener::Input::AccessResponse(Some((id, AccessControlResponse::Accepted)))
						}
						listener::Action::OpenConnection(_, opened) => break Some(*opened),
						_ => break None,
					};
				};
				match opened {
					Some((pack, c)) => Connected(pack, c),
					None => NoAction,
				}
			}
			ConnectEntity::PendingC(c, _) => c.handle_packet(Ok((packet, remote_sa)), now),
			ConnectEntity::Done(Some(c)) => {
				if let Packet::Control(ControlPacket {
					control_type: ControlTypes::Handshake(hs),
					..
				}) = &packet
				{
					match c.handshake.handle_handshake(hs.clone()) {
						Some(control_type) => SendPacket((
							Packet::Control(ControlPacket {
								control_type,
								..packet.control().unwrap().clone() // this is chekced in the pattern, but can't be @'d
							}),
							remote_sa,
						)),
						None => NoAction,
					}
				} else {
					NoAction
				}
			}
			_ => unreachable!("ConnectEntity is drained"),
		};

		match res {
			Reject(_, _) => panic!("Reject?"),
			SendPacket(pack) => conn.send_lossy(sim, now, pack),
			Connected(Some(pack), c) => {
				conn.send_lossy(sim, now, pack);
				*self = ConnectEntity::Done(Some(c));
			}
			Connected(None, conn) => *self = ConnectEntity::Done(Some(conn)),
			NotHandled(_) | ConnectionResult::NoAction => {}
			Failure(_) => {}
			RequestAccess(_) => {}
		}
	}

	fn handle_tick(&mut self, now: Instant, sim: &mut RandomLossSimulation, conn: &mut NetworkSimulator) {
		let nct = match self {
			ConnectEntity::PendingL(_) | ConnectEntity::Done(_) => return,
			ConnectEntity::PendingC(_, nct) => nct,
		};

		if now >= *nct {
			*nct = nct.saturating_add(CONN_TICK_TIME);
			let res = match self {
				ConnectEntity::PendingC(c, _) => c.handle_tick(now),
				_ => unreachable!(),
			};
			match res {
				ConnectionResult::Reject(_, _) => panic!("Reject?"),
				ConnectionResult::SendPacket(pack) => {
					conn.send_lossy(sim, now, pack);
				}
				ConnectionResult::Connected(Some(pack), c) => {
					conn.send_lossy(sim, now, pack);
					*self = ConnectEntity::Done(Some(c));
				}
				ConnectionResult::Connected(None, conn) => *self = ConnectEntity::Done(Some(conn)),
				ConnectionResult::NotHandled(_) | ConnectionResult::NoAction => {}
				ConnectionResult::Failure(_) => {}
				ConnectionResult::RequestAccess(_) => {}
			}
		}
	}

	fn next_tick_time(&self) -> Option<Instant> {
		match self {
			ConnectEntity::Done(_) | ConnectEntity::PendingL(_) => None,
			ConnectEntity::PendingC(_, ntt) => Some(*ntt),
		}
	}
}

#[test]
fn precise_ts0() {
	let r_sa = ([127, 0, 0, 1], 2222).into();
	let s_sa: SocketAddr = ([127, 0, 0, 1], 2224).into();

	let seqno = SeqNumber::new_truncate(0);
	let s_sid = SocketId(1234);
	let r_sid = SocketId(5678);

	let rtt2 = Duration::from_millis(500);

	let start = Instant::now();

	let send = ConnectEntity::PendingC(
		Connect::new(
			r_sa,
			s_sa.ip(),
			ConnInitSettings {
				local_sockid: s_sid,
				send_latency: Duration::from_millis(2000),
				..ConnInitSettings::default()
			},
			None,
			seqno,
		),
		start,
	);

	let recv = ConnectEntity::PendingL(MultiplexListener::new(
		start,
		r_sa,
		ConnInitSettings {
			local_sockid: r_sid,
			..ConnInitSettings::default()
		},
	));

	let conn = NetworkSimulator::new(s_sa, r_sa);

	let sim = RandomLossSimulation {
		rng: StdRng::seed_from_u64(0),
		delay_dist: Normal::new(rtt2.as_secs_f64(), 0.0).unwrap(),
		drop_dist: Bernoulli::new(0.).unwrap(),
	};

	let (a, b) = complete(
		Conn {
			a: send,
			b: recv,
			conn,
			sim,
		},
		start,
	);

	// The caller times its induction round trip.
	assert_eq!(a.settings.rtt, rtt2 * 2);
	assert_eq!(a.settings.socket_start_time, start.saturating_add(rtt2 * 2));
	// The listener answered the induction without keeping state, so it starts from libsrt's
	// initial 100ms RTT, half of it before the conclusion arrived; each receiver re-anchors
	// its clock on the first packet it gets.
	let handshake_rtt = Duration::from_millis(100);
	assert_eq!(b.settings.rtt, handshake_rtt);
	assert_eq!(
		b.settings.socket_start_time,
		start.saturating_add(rtt2 * 3).saturating_sub(handshake_rtt / 2)
	);
}

#[test]
fn lossy_connect() {
	// previously failing seeds
	do_lossy_connect(2687748015417457250);

	for _ in 0..100 {
		let seed = rand::random();
		println!("Connect seed is {seed}");
		do_lossy_connect(seed);
	}
}

fn do_lossy_connect(seed: u64) {
	let c_sa: SocketAddr = ([127, 0, 0, 1], 2222).into();
	let l_sa: SocketAddr = ([127, 0, 0, 1], 2224).into();

	let start_seqno = SeqNumber::new_truncate(0);

	let r_sid = SocketId(1234);
	let s_sid = SocketId(2234);

	let start = Instant::now();

	let conn = NetworkSimulator::new(c_sa, l_sa);

	let sim = RandomLossSimulation {
		rng: StdRng::seed_from_u64(seed),
		delay_dist: Normal::new(0.02, 0.02).unwrap(),
		drop_dist: Bernoulli::new(0.7).unwrap(),
	};

	let c = ConnectEntity::PendingC(
		Connect::new(
			l_sa,
			c_sa.ip(),
			ConnInitSettings {
				local_sockid: s_sid,
				..ConnInitSettings::default()
			},
			None,
			start_seqno,
		),
		start,
	);

	let l = ConnectEntity::PendingL(MultiplexListener::new(
		start,
		l_sa,
		ConnInitSettings {
			local_sockid: r_sid,
			..ConnInitSettings::default()
		},
	));

	complete(Conn { a: c, b: l, conn, sim }, start);
}

fn complete(mut conn: Conn, start: Instant) -> (Connection, Connection) {
	const TIME_LIMIT: Duration = Duration::from_secs(20);

	let mut current_time = start;

	loop {
		assert!(current_time - start < TIME_LIMIT);

		let sender_time = loop {
			match conn.conn.sender.select_next_input(
				current_time,
				conn.a
					.next_tick_time()
					.unwrap_or(current_time.saturating_add(Duration::from_secs(1))),
			) {
				(time, Input::Packet(Ok((packet, sa)))) => {
					debug!("b->a {:?}", packet);
					conn.a.handle_packet(packet, time, sa, &mut conn.conn, &mut conn.sim)
				}
				(time, Input::Timer) => break time,
				_ => unreachable!(),
			}
		};
		let recvr_time = loop {
			match conn.conn.receiver.select_next_input(
				current_time,
				conn.b
					.next_tick_time()
					.unwrap_or(current_time.saturating_add(Duration::from_secs(1))),
			) {
				(time, Input::Packet(Ok((packet, sa)))) => {
					debug!("a->b {:?}", packet);
					conn.b.handle_packet(packet, time, sa, &mut conn.conn, &mut conn.sim)
				}
				(time, Input::Timer) => break time,
				_ => unreachable!(),
			}
		};

		conn.a.handle_tick(current_time, &mut conn.sim, &mut conn.conn);
		conn.b.handle_tick(current_time, &mut conn.sim, &mut conn.conn);

		if let (ConnectEntity::Done(a), ConnectEntity::Done(b)) = (&mut conn.a, &mut conn.b) {
			return (a.take().unwrap(), b.take().unwrap());
		}

		let next_time = min(sender_time, recvr_time);

		current_time = next_time;
	}
}
