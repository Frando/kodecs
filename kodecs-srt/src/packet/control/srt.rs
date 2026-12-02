use std::{
	fmt::{self, Formatter},
	time::Duration,
};

use bitflags::bitflags;
use bytes::{Buf, BufMut};
use log::warn;

use crate::{options::SrtVersion, packet::PacketParseError};

/// The SRT-specific control packets this crate speaks, carried as `ControlTypes::Srt` or as
/// handshake extensions.
///
/// Key material (3, 4), congestion (6), filter (7), and group (8) extensions are not
/// represented: a handshake carrying one is refused (see `HsV5Info::unsupported`), and a
/// standalone one fails to parse.
#[derive(Clone, Eq, PartialEq)]
pub enum SrtControlPacket {
	/// SRT handshake reject
	/// ID = 0
	Reject,

	/// SRT handshake request
	/// ID = 1
	HandshakeRequest(SrtHandshake),

	/// SRT handshake response
	/// ID = 2
	HandshakeResponse(SrtHandshake),

	/// Stream identifier
	/// ID = 5
	StreamId(String),
}

/// The SRT handshake object
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct SrtHandshake {
	/// The SRT version
	/// Serialized just as the u32 that SrtVersion serialized to
	pub version: SrtVersion,

	/// SRT connection init flags
	pub flags: SrtShakeFlags,

	/// The peer's TSBPD latency (latency to send at)
	/// This is serialized as the upper 16 bits of the third 32-bit word
	/// source: <https://github.com/Haivision/srt/blob/4f7f2beb2e1e306111b9b11402049a90cb6d3787/srtcore/core.cpp#L1341-L1353>
	pub send_latency: Duration,

	/// The TSBPD latency (latency to recv at)
	/// This is serialized as the lower 16 bits of the third 32-bit word
	/// see csrtcc.cpp:132 in the reference implementation
	pub recv_latency: Duration,
}

bitflags! {
	#[derive(Copy, Clone, Debug, Eq, PartialEq)]
	pub struct SrtShakeFlags: u32 {
		/// Timestamp-based Packet delivery real-time data sender
		const TSBPDSND = 0x1;

		/// Timestamp-based Packet delivery real-time data receiver
		const TSBPDRCV = 0x2;

		/// HaiCrypt AES-128/192/256-CTR
		/// also represents if it supports the encryption flags in the data packet
		const HAICRYPT = 0x4;

		/// Drop real-time data packets too late to be processed in time
		const TLPKTDROP = 0x8;

		/// Periodic NAK report
		const NAKREPORT = 0x10;

		/// One bit in payload packet msgno is "retransmitted" flag
		const REXMITFLG = 0x20;

		/// This entity supports stream ID packets
		const STREAM = 0x40;

		/// Again not sure... TODO:
		const PACKET_FILTER = 0x80;

		// currently implemented flags
		const SUPPORTED = Self::TSBPDSND.bits() | Self::TSBPDRCV.bits() | Self::HAICRYPT.bits() | Self::REXMITFLG.bits();
	}
}

fn le_bytes_to_string(le_bytes: &mut impl Buf) -> Result<String, PacketParseError> {
	// An empty string still takes one padded word, so zero words is malformed.
	if le_bytes.remaining() == 0 || !le_bytes.remaining().is_multiple_of(4) {
		return Err(PacketParseError::NotEnoughData);
	}

	let mut str_bytes = Vec::with_capacity(le_bytes.remaining());

	while le_bytes.remaining() > 4 {
		str_bytes.extend(le_bytes.try_get_u32_le()?.to_be_bytes());
	}

	// make sure to skip padding bytes if any for the last word
	match le_bytes.try_get_u32_le()?.to_be_bytes() {
		[a, 0, 0, 0] => str_bytes.push(a),
		[a, b, 0, 0] => str_bytes.extend([a, b]),
		[a, b, c, 0] => str_bytes.extend([a, b, c]),
		[a, b, c, d] => str_bytes.extend([a, b, c, d]),
	}

	String::from_utf8(str_bytes).map_err(|e| PacketParseError::StreamTypeNotUtf8(e.utf8_error()))
}

fn string_to_le_bytes(str: &str, into: &mut impl BufMut) {
	let (words, remainder) = str.as_bytes().as_chunks::<4>();
	for &[a, b, c, d] in words {
		into.put(&[d, c, b, a][..]);
	}

	// add padding bytes for the final word if needed
	match *remainder {
		[a, b, c] => into.put(&[0, c, b, a][..]),
		[a, b] => into.put(&[0, 0, b, a][..]),
		[a] => into.put(&[0, 0, 0, a][..]),
		[] => {} // exact multiple of 4
		_ => unreachable!(),
	}
}

impl SrtControlPacket {
	pub fn parse<T: Buf>(packet_type: u16, buf: &mut T) -> Result<SrtControlPacket, PacketParseError> {
		use self::SrtControlPacket::*;

		match packet_type {
			0 => Ok(Reject),
			1 => Ok(HandshakeRequest(SrtHandshake::parse(buf)?)),
			2 => Ok(HandshakeResponse(SrtHandshake::parse(buf)?)),
			5 => {
				// the stream id string is stored as 32-bit little endian words
				// https://tools.ietf.org/html/draft-sharabayko-mops-srt-01#section-3.2.1.3
				le_bytes_to_string(buf).map(StreamId)
			}
			_ => Err(PacketParseError::UnsupportedSrtExtensionType(packet_type)),
		}
	}

	/// Get the value to fill the reserved area with
	pub fn type_id(&self) -> u16 {
		use self::SrtControlPacket::*;

		match self {
			Reject => 0,
			HandshakeRequest(_) => 1,
			HandshakeResponse(_) => 2,
			StreamId(_) => 5,
		}
	}

	pub fn serialize<T: BufMut>(&self, into: &mut T) {
		use self::SrtControlPacket::*;

		match self {
			HandshakeRequest(s) | HandshakeResponse(s) => {
				s.serialize(into);
			}
			Reject => {}
			StreamId(str) => {
				// the stream id string is stored as 32-bit little endian words
				// https://tools.ietf.org/html/draft-sharabayko-mops-srt-01#section-3.2.1.3
				string_to_le_bytes(str, into);
			}
		}
	}

	// size in 32-bit words
	pub fn size_words(&self) -> u16 {
		use self::SrtControlPacket::*;

		match self {
			Reject => 0,
			// 3 32-bit words, version, flags, latency
			HandshakeRequest(_) | HandshakeResponse(_) => 3,
			// Round up to the nearest word. A stream id is at most 512 bytes (`StreamId`), so
			// this fits.
			StreamId(str) => str.len().div_ceil(4) as u16,
		}
	}
}

impl SrtHandshake {
	pub fn parse<T: Buf>(buf: &mut T) -> Result<SrtHandshake, PacketParseError> {
		if buf.remaining() < 12 {
			return Err(PacketParseError::NotEnoughData);
		}

		let version = SrtVersion::parse(buf.try_get_u32()?);

		let shake_flags = buf.try_get_u32()?;
		let flags = match SrtShakeFlags::from_bits(shake_flags) {
			Some(i) => i,
			None => {
				warn!("Unrecognized SRT flags: 0b{:b}", shake_flags);
				SrtShakeFlags::from_bits_truncate(shake_flags)
			}
		};
		let peer_latency = buf.try_get_u16()?;
		let latency = buf.try_get_u16()?;

		Ok(SrtHandshake {
			version,
			flags,
			send_latency: Duration::from_millis(u64::from(peer_latency)),
			recv_latency: Duration::from_millis(u64::from(latency)),
		})
	}

	pub fn serialize<T: BufMut>(&self, into: &mut T) {
		into.put_u32(self.version.to_u32());
		into.put_u32(self.flags.bits());
		// upper 16 bits are peer latency
		into.put_u16(self.send_latency.as_millis() as u16); // TODO: handle overflow

		// lower 16 is latency
		into.put_u16(self.recv_latency.as_millis() as u16); // TODO: handle overflow
	}
}

impl fmt::Debug for SrtControlPacket {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		match self {
			SrtControlPacket::Reject => write!(f, "reject"),
			SrtControlPacket::HandshakeRequest(req) => write!(f, "hsreq={req:?}"),
			SrtControlPacket::HandshakeResponse(resp) => write!(f, "hsresp={resp:?}"),
			SrtControlPacket::StreamId(sid) => write!(f, "streamid={sid}"),
		}
	}
}

#[cfg(test)]
mod tests {
	use super::{SrtControlPacket, SrtHandshake, SrtShakeFlags};

	use crate::{options::*, packet::*};

	use std::{io::Cursor, time::Duration};

	#[test]
	fn deser_ser_shake() {
		let handshake = Packet::Control(ControlPacket {
			timestamp: TimeStamp::from_micros(123_141),
			dest_sockid: SocketId(123),
			control_type: ControlTypes::Srt(SrtControlPacket::HandshakeRequest(SrtHandshake {
				version: SrtVersion::CURRENT,
				flags: SrtShakeFlags::empty(),
				send_latency: Duration::from_millis(4000),
				recv_latency: Duration::from_millis(3000),
			})),
		});

		let mut buf = Vec::new();
		handshake.serialize(&mut buf);

		let deserialized = Packet::parse(&mut Cursor::new(buf), false).unwrap();

		assert_eq!(handshake, deserialized);
	}

	#[test]
	fn ser_deser_sid() {
		let sid = Packet::Control(ControlPacket {
			timestamp: TimeStamp::from_micros(123),
			dest_sockid: SocketId(1234),
			control_type: ControlTypes::Srt(SrtControlPacket::StreamId("Hellohelloheloo".into())),
		});

		let mut buf = Vec::new();
		sid.serialize(&mut buf);

		let deser = Packet::parse(&mut Cursor::new(buf), false).unwrap();

		assert_eq!(sid, deser);
	}
}
