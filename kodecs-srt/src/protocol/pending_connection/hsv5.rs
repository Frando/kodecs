//! Defines the HSV5 "state machine"

use std::{
	cmp::{max, min},
	net::SocketAddr,
};

use kio::clock::Instant;

use crate::{connection::ConnectionSettings, options::*, packet::*, settings::*};

use super::{ConnectError, ConnectionReject};

/// The smallest packet size a peer may negotiate, libsrt's smallest `SRTO_MSS`. Below it a
/// message would split into a packet per byte, or never finish splitting at zero.
pub(crate) const MIN_PACKET_SIZE: PacketSize = PacketSize(76);

/// The IPv4, UDP, and SRT header bytes libsrt takes out of the MSS to size a payload.
const PACKET_OVERHEAD: u64 = 20 + 8 + 16;

/// The MSS both sides can send: the smaller of `settings`' and the peer's `mss`.
pub(crate) fn segment_size(settings: &ConnInitSettings, mss: PacketSize) -> PacketSize {
	min(settings.max_segment_size, mss)
}

/// The largest payload this side sends to a peer advertising `mss`: what our own setting
/// allows, within the segment both sides can send.
fn payload_size(settings: &ConnInitSettings, mss: PacketSize) -> PacketSize {
	let segment = segment_size(settings, mss);
	min(
		settings.max_payload_size,
		PacketSize(segment.0.saturating_sub(PACKET_OVERHEAD)),
	)
}

pub enum GenHsv5Result {
	Accept(HandshakeVsInfo, ConnectionSettings),
	NotHandled(ConnectError),
	Reject(ConnectionReject),
}

pub fn gen_access_control_response(
	now: Instant,
	settings: &mut ConnInitSettings,
	from: SocketAddr,
	induction_time: Instant,
	with_hsv5: HandshakeControlInfo,
	incoming: HsV5Info,
) -> GenHsv5Result {
	if let Some(unsupported) = incoming.unsupported {
		return GenHsv5Result::Reject(ConnectionReject::Rejecting(unsupported.reject_reason()));
	}

	if with_hsv5.max_packet_size < MIN_PACKET_SIZE {
		return GenHsv5Result::Reject(ConnectionReject::Rejecting(CoreRejectReason::Rogue.into()));
	}

	let hs = match incoming.ext_hs {
		Some(SrtControlPacket::HandshakeRequest(hs)) => hs,
		Some(_) => return GenHsv5Result::NotHandled(ConnectError::ExpectedHsReq),
		None => return GenHsv5Result::NotHandled(ConnectError::ExpectedExtFlags),
	};

	let sid = if let HandshakeVsInfo::V5(info) = &with_hsv5.info {
		info.sid.clone()
	} else {
		None
	};

	let rtt = now - induction_time;

	GenHsv5Result::Accept(
		HandshakeVsInfo::V5(HsV5Info {
			ext_hs: Some(SrtControlPacket::HandshakeResponse(SrtHandshake {
				version: SrtVersion::CURRENT,
				flags: SrtShakeFlags::SUPPORTED,
				send_latency: settings.send_latency,
				recv_latency: settings.recv_latency,
			})),
			sid,
			unsupported: None,
		}),
		ConnectionSettings {
			remote: from,
			rtt,
			socket_start_time: now.saturating_sub(rtt / 2), // initiate happened 0.5RTT ago
			remote_sockid: with_hsv5.socket_id,
			init_seq_num: with_hsv5.init_seq_num,
			stream_id: incoming.sid,
			max_flow_size: max(settings.max_flow_size, with_hsv5.max_flow_size),
			max_payload_size: payload_size(settings, with_hsv5.max_packet_size),
			send_tsbpd_latency: max(settings.send_latency, hs.recv_latency),
			recv_tsbpd_latency: max(settings.recv_latency, hs.send_latency),
			bandwidth: settings.bandwidth.clone(),
			local_sockid: settings.local_sockid,
			recv_buffer_size: settings.recv_buffer_size,
			send_buffer_size: settings.send_buffer_size,
			statistics_interval: settings.statistics_interval,
			peer_idle_timeout: settings.peer_idle_timeout,
			too_late_packet_drop: settings.too_late_packet_drop,
		},
	)
}

#[derive(Debug, Clone)] // TOOD: make not clone
pub struct StartedInitiator {
	settings: ConnInitSettings,
	streamid: Option<String>,
	initiate_time: Instant,
}

// TODO: this could check that the responder returns the same initial sequence number that we send
pub fn start_hsv5_initiation(
	settings: ConnInitSettings,
	streamid: Option<String>,
	now: Instant,
) -> (HandshakeVsInfo, StartedInitiator) {
	(
		HandshakeVsInfo::V5(HsV5Info {
			ext_hs: Some(SrtControlPacket::HandshakeRequest(SrtHandshake {
				version: SrtVersion::CURRENT,
				flags: SrtShakeFlags::SUPPORTED,
				send_latency: settings.send_latency,
				recv_latency: settings.recv_latency,
			})),
			sid: streamid.clone(),
			unsupported: None,
		}),
		StartedInitiator {
			settings,
			streamid,
			initiate_time: now,
		},
	)
}

impl StartedInitiator {
	#[allow(clippy::result_large_err, reason = "once per handshake")]
	pub fn finish_hsv5_initiation(
		self,
		response: &HandshakeControlInfo,
		from: SocketAddr,
		now: Instant,
	) -> Result<ConnectionSettings, ConnectError> {
		// TODO: factor this out with above...
		let incoming = match &response.info {
			HandshakeVsInfo::V5(hs) => hs,
			i => return Err(ConnectError::UnsupportedProtocolVersion(i.version())),
		};

		let hs = match incoming.ext_hs {
			Some(SrtControlPacket::HandshakeResponse(hs)) => hs,
			Some(_) => return Err(ConnectError::ExpectedHsResp),
			None => return Err(ConnectError::ExpectedExtFlags),
		};

		// validate response
		Ok(ConnectionSettings {
			remote: from,
			rtt: now - self.initiate_time,
			socket_start_time: self.initiate_time,
			init_seq_num: response.init_seq_num,
			remote_sockid: response.socket_id,
			stream_id: self.streamid,
			max_flow_size: max(self.settings.max_flow_size, response.max_flow_size),
			max_payload_size: payload_size(&self.settings, response.max_packet_size),
			send_tsbpd_latency: max(self.settings.send_latency, hs.recv_latency),
			recv_tsbpd_latency: max(self.settings.recv_latency, hs.send_latency),
			bandwidth: self.settings.bandwidth,
			local_sockid: self.settings.local_sockid,
			recv_buffer_size: self.settings.recv_buffer_size,
			send_buffer_size: self.settings.send_buffer_size,
			statistics_interval: self.settings.statistics_interval,
			peer_idle_timeout: self.settings.peer_idle_timeout,
			too_late_packet_drop: self.settings.too_late_packet_drop,
		})
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	/// The MSS is a whole IP packet, so a payload is the smaller MSS less the headers, and never
	/// more than this side's own setting.
	#[test]
	fn the_payload_fits_the_smaller_mss() {
		let settings = ConnInitSettings::default();
		assert_eq!(settings.max_segment_size, PacketSize(1500));
		assert_eq!(payload_size(&settings, PacketSize(1500)), PacketSize(1316));
		assert_eq!(payload_size(&settings, PacketSize(9000)), PacketSize(1316));
		assert_eq!(segment_size(&settings, PacketSize(9000)), PacketSize(1500));
		// What libsrt sends a caller that advertised its payload size as the MSS.
		assert_eq!(payload_size(&settings, PacketSize(1316)), PacketSize(1272));
		assert_eq!(payload_size(&settings, MIN_PACKET_SIZE), PacketSize(32));
	}
}
