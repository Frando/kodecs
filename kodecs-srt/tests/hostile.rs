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
	packet::{
		ControlPacket, ControlTypes, KeyingMaterialMessage, Packet, SeqNumber, SocketId, SrtControlPacket, TimeStamp,
	},
	protocol::handshake::Handshake,
	settings::{CipherSettings, ConnInitSettings, KeySettings, KeySize, Passphrase},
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

/// Key material: the header libsrt sends with any flags, cipher, lengths, and body, so parsing
/// and unwrapping see contradictions rather than a bad signature.
fn key_material() -> impl Strategy<Value = Vec<u8>> {
	(
		any::<u8>(),
		0u8..4,
		0u8..8,
		0u8..10,
		proptest::collection::vec(any::<u8>(), 0..120),
	)
		.prop_map(|(flags, cipher, salt_words, key_words, body)| {
			// Version 1, keying material, "HAI", reserved bits and the key flags.
			let mut bytes = vec![0x12, 0x20, 0x29, flags];
			bytes.extend_from_slice(&0u32.to_be_bytes()); // keki
			bytes.extend_from_slice(&[cipher, 0, 2, 0]);
			bytes.extend_from_slice(&[0, 0, salt_words, key_words]);
			bytes.extend_from_slice(&body);
			bytes
		})
}

fn peer() -> SocketAddr {
	([127, 0, 0, 1], 9000).into()
}

fn start() -> Instant {
	Instant::ZERO.saturating_add(Duration::from_secs(60))
}

fn key_settings() -> KeySettings {
	KeySettings {
		direction: kodecs_srt::settings::MediaDirection::Send,
		key_size: KeySize::AES128,
		passphrase: Passphrase::try_from("a passphrase".to_string()).unwrap(),
	}
}

/// A connection that sent data, encrypted or not.
fn connection(encrypted: bool) -> DuplexConnection {
	DuplexConnection::new(Connection {
		settings: ConnectionSettings {
			remote: peer(),
			remote_sockid: SocketId(1),
			local_sockid: SocketId(2),
			peer_last_seen: start(),
			peer_too_late_packet_drop: true,
			socket_start_time: start(),
			rtt: Duration::from_millis(100),
			init_seq_num: SeqNumber::new_truncate(1000),
			cipher: encrypted.then(|| CipherSettings::new_random(&key_settings(), &Default::default())),
			max_payload_size: PacketSize(1316),
			max_recv_payload_size: PacketSize(1456),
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
		encrypted: bool,
	) {
		let mut connection = connection(encrypted);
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

	/// Key material that parses never panics a connection's key refresh, encrypted or not, nor
	/// a listener unwrapping it.
	#[test]
	fn key_material_never_panics(kms in proptest::collection::vec(key_material(), 1..10), encrypted: bool) {
		let mut connection = connection(encrypted);
		let now = start();
		for bytes in kms {
			let Ok(km) = KeyingMaterialMessage::parse(&mut &bytes[..]) else {
				continue;
			};
			let _ = CipherSettings::new(&key_settings(), &Default::default(), &km);
			for packet in [SrtControlPacket::KeyRefreshRequest(Box::new(km.clone())), SrtControlPacket::KeyRefreshResponse(Box::new(km))] {
				let packet = Packet::Control(ControlPacket {
					timestamp: TimeStamp::from_micros(0),
					dest_sockid: SocketId(2),
					control_type: ControlTypes::Srt(packet),
				});
				connection.handle_packet_input(now, Ok((packet, peer())));
			}
			while connection.next_packet(now).is_some() {}
		}
	}

	/// The listener takes any packets from any of a few addresses, accepting what asks, with or
	/// without a passphrase.
	#[test]
	fn a_listener_never_panics(
		datagrams in proptest::collection::vec((datagram(), 0u16..4, 0u64..3_000_000), 1..40),
		passphrase: bool,
	) {
		let settings = ConnInitSettings {
			key_settings: passphrase.then(key_settings),
			..ConnInitSettings::default()
		};
		let mut listener = MultiplexListener::new(start(), "127.0.0.1:9001".parse().unwrap(), settings);
		let mut now = start();
		for (datagram, port, gap) in datagrams {
			now = now.saturating_add(Duration::from_micros(gap));
			let Ok(packet) = Packet::parse(&mut &datagram[..], false) else {
				continue;
			};
			let mut input = Input::Packet(Ok((packet, ([127, 0, 0, 1], 9000 + port).into())));
			loop {
				input = match listener.handle_input(now, input) {
					Action::RequestAccess(id, _) => Input::AccessResponse(Some((id, AccessControlResponse::Accepted(None)))),
					_ => break,
				};
			}
			let _ = listener.handle_input(now, Input::Timer);
		}
	}
}
