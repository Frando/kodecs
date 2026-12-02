use std::time::Duration;

use rand::random;

use crate::{options, packet::Packet};

use super::*;

#[derive(Debug, Clone)]
pub struct ConnInitSettings {
	pub local_sockid: SocketId,
	pub send_latency: Duration,
	pub recv_latency: Duration,
	pub peer_idle_timeout: Duration,
	pub bandwidth: options::LiveBandwidthMode,
	pub statistics_interval: Duration,
	pub too_late_packet_drop: bool,
	/// Receive buffer size in packets
	pub recv_buffer_size: options::PacketCount,
	/// Size of the send buffer, in packets
	pub send_buffer_size: options::PacketCount,
	/// The MSS the handshake advertises: the largest IP packet, headers included, as libsrt's
	/// `SRTO_MSS`. The connection uses the smaller of its own and the peer's.
	pub max_segment_size: options::PacketSize,
	/// The largest payload this side puts in a data packet, if the MSS leaves room for it.
	pub max_payload_size: options::PacketSize,
	pub max_flow_size: options::PacketCount,
	/// The passphrase, if connections are encrypted.
	pub key_settings: Option<KeySettings>,
	pub key_refresh: KeyMaterialRefreshSettings,
}

impl Default for ConnInitSettings {
	fn default() -> Self {
		options::SocketOptions::default().into()
	}
}

impl ConnInitSettings {
	pub fn copy_randomize(&self) -> ConnInitSettings {
		ConnInitSettings {
			local_sockid: random(),
			..self.clone()
		}
	}
}

impl From<options::SocketOptions> for ConnInitSettings {
	fn from(options: options::SocketOptions) -> Self {
		Self {
			local_sockid: random(),
			send_latency: options.sender.peer_latency,
			recv_latency: options.receiver.latency,
			peer_idle_timeout: options.session.peer_idle_timeout,
			bandwidth: options.sender.bandwidth,
			statistics_interval: options.session.statistics_interval,
			recv_buffer_size: options.receiver.buffer_size / (options.session.max_segment_size - Packet::HEADER_SIZE),
			send_buffer_size: options.sender.buffer_size / (options.session.max_segment_size - Packet::HEADER_SIZE),
			max_segment_size: options.session.max_segment_size,
			max_payload_size: options.sender.max_payload_size,
			max_flow_size: options.sender.flow_control_window_size,
			too_late_packet_drop: options.receiver.too_late_packet_drop,
			key_settings: options.encryption.passphrase.clone().map(|passphrase| KeySettings {
				key_size: options.encryption.key_size,
				passphrase,
			}),
			// Validation refuses a schedule this would not take.
			key_refresh: KeyMaterialRefreshSettings::new(
				options.encryption.km_refresh.period.0 as usize,
				options.encryption.km_refresh.pre_announcement_period.0 as usize,
			)
			.unwrap_or_default(),
		}
	}
}
