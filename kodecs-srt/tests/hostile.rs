//! Whatever a peer sends, parsing and the state machines it reaches never panic.
//!
//! Random bytes rarely get past the header, so each generator also builds datagrams that start
//! as a real control packet of a given type and carry an arbitrary body.

use std::{net::SocketAddr, time::Duration};

use bytes::Bytes;
use kio::clock::Instant;
use proptest::prelude::*;

use kodecs_srt::{
	connection::{Connection, ConnectionSettings, DuplexConnection},
	listener::{AccessControlResponse, Action, Input, MultiplexListener},
	options::{PacketCount, PacketSize},
	packet::{Packet, SeqNumber, SocketId},
	protocol::handshake::Handshake,
	settings::ConnInitSettings,
};

/// A datagram: arbitrary bytes, or a control header of a chosen type before arbitrary bytes.
fn datagram() -> impl Strategy<Value = Vec<u8>> {
	let raw = proptest::collection::vec(any::<u8>(), 0..1600);
	// Handshake, keepalive, ACK, NAK, congestion warning, shutdown, ACK2, drop request, peer
	// error, and the SRT extension type.
	let control_type = prop_oneof![0u16..=8, Just(0x7fff)];
	let shaped = (
		control_type,
		any::<u16>(),
		any::<u32>(),
		// The test connection's socket id, a listener's 0, or anything.
		prop_oneof![Just(2u32), Just(0u32), any::<u32>()],
		proptest::collection::vec(any::<u8>(), 0..400),
	)
		.prop_map(|(control_type, subtype, info, dest, body)| {
			let mut bytes = Vec::with_capacity(16 + body.len());
			bytes.extend_from_slice(&(0x8000 | control_type).to_be_bytes());
			bytes.extend_from_slice(&subtype.to_be_bytes());
			bytes.extend_from_slice(&info.to_be_bytes());
			bytes.extend_from_slice(&0u32.to_be_bytes()); // timestamp
			bytes.extend_from_slice(&dest.to_be_bytes());
			bytes.extend_from_slice(&body);
			bytes
		});
	// A handshake body: UDT version 5, an induction or conclusion, then arbitrary fields and
	// extensions.
	let handshake = (
		any::<bool>(),
		proptest::collection::vec(any::<u8>(), 0..40),
		proptest::collection::vec(any::<u8>(), 0..300),
	)
		.prop_map(|(conclusion, fields, extensions)| {
			let mut bytes = vec![0x80, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
			bytes.extend_from_slice(&5u32.to_be_bytes());
			let mut fields = fields;
			fields.resize(40, 0);
			// The shake type sits at byte 20 of the handshake body.
			let shake: i32 = if conclusion { -1 } else { 1 };
			fields[16..20].copy_from_slice(&shake.to_be_bytes());
			bytes.extend_from_slice(&fields[4..]);
			bytes.extend_from_slice(&extensions);
			bytes
		});
	prop_oneof![raw, shaped, handshake]
}

fn peer() -> SocketAddr {
	([127, 0, 0, 1], 9000).into()
}

fn start() -> Instant {
	Instant::ZERO.saturating_add(Duration::from_secs(60))
}

fn connection() -> DuplexConnection {
	DuplexConnection::new(Connection {
		settings: ConnectionSettings {
			remote: peer(),
			remote_sockid: SocketId(1),
			local_sockid: SocketId(2),
			socket_start_time: start(),
			rtt: Duration::from_millis(100),
			init_seq_num: SeqNumber::new_truncate(1000),
			max_payload_size: PacketSize(1316),
			max_flow_size: PacketCount(8192),
			send_tsbpd_latency: Duration::from_millis(120),
			recv_tsbpd_latency: Duration::from_millis(120),
			stream_id: None,
			bandwidth: Default::default(),
			recv_buffer_size: PacketCount(8192),
			send_buffer_size: PacketCount(8192),
			statistics_interval: Duration::from_secs(1),
			peer_idle_timeout: Duration::from_secs(5),
			too_late_packet_drop: true,
		},
		handshake: Handshake::Connector,
	})
}

proptest! {
	#![proptest_config(ProptestConfig::with_cases(2000))]

	#[test]
	fn parsing_never_panics(datagram in datagram(), ipv6: bool) {
		let _ = Packet::parse(&mut &datagram[..], ipv6);
	}

	/// An open connection that sent data takes any packets at any spacing.
	#[test]
	fn a_connection_never_panics(
		datagrams in proptest::collection::vec((datagram(), 0u64..300_000), 1..40),
	) {
		let mut connection = connection();
		let mut now = start();
		for i in 0..20u8 {
			connection.handle_data_input(now, Some((now, Bytes::from(vec![i; 1316]))));
		}
		for (datagram, gap) in datagrams {
			now = now.saturating_add(Duration::from_micros(gap));
			if let Ok(packet) = Packet::parse(&mut &datagram[..], false) {
				connection.handle_packet_input(now, Ok((packet, peer())));
			}
			connection.check_timers(now);
			while connection.next_packet(now).is_some() {}
			while connection.next_data(now).is_some() {}
		}
	}

	/// The listener takes any packets from any of a few addresses, accepting what asks.
	#[test]
	fn a_listener_never_panics(
		datagrams in proptest::collection::vec((datagram(), 0u16..4, 0u64..3_000_000), 1..40),
	) {
		let mut listener = MultiplexListener::new(start(), "127.0.0.1:9001".parse().unwrap(), ConnInitSettings::default());
		let mut now = start();
		for (datagram, port, gap) in datagrams {
			now = now.saturating_add(Duration::from_micros(gap));
			let Ok(packet) = Packet::parse(&mut &datagram[..], false) else {
				continue;
			};
			let mut input = Input::Packet(Ok((packet, ([127, 0, 0, 1], 9000 + port).into())));
			loop {
				input = match listener.handle_input(now, input) {
					Action::RequestAccess(id, _) => Input::AccessResponse(Some((id, AccessControlResponse::Accepted))),
					_ => break,
				};
			}
			let _ = listener.handle_input(now, Input::Timer);
		}
	}
}
