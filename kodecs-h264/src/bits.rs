use std::borrow::Cow;

use crate::{Error, Result};

/// Reads the bits of an RBSP most significant first, with the exp-Golomb codes of 9.1.
///
/// [`BitReader::ebsp`] reads a NAL unit payload as it sits in the bitstream, dropping each
/// emulation prevention byte (7.4.1) as it goes; [`BitReader::new`] reads bytes that have none.
/// H.265 shares this syntax, so its parsers use this reader too.
#[derive(Clone, Debug)]
pub struct BitReader<'a> {
	/// The unread bytes after `byte`.
	data: &'a [u8],
	/// The current byte, its unread bits the low `bits` ones.
	byte: u8,
	bits: u32,
	/// Whether to drop emulation prevention bytes.
	ebsp: bool,
	/// Zero bytes in a row just read, for spotting an emulation prevention byte.
	zeros: u8,
	/// Emulation prevention bytes dropped so far.
	epb: usize,
}

impl<'a> BitReader<'a> {
	/// A reader over `rbsp`, which holds no emulation prevention bytes.
	pub fn new(rbsp: &'a [u8]) -> Self {
		Self::with(rbsp, false)
	}

	/// A reader over a NAL unit payload (the bytes after its header), dropping its emulation
	/// prevention bytes and refusing the start codes they keep out.
	pub fn ebsp(payload: &'a [u8]) -> Self {
		Self::with(payload, true)
	}

	fn with(data: &'a [u8], ebsp: bool) -> Self {
		Self {
			data,
			byte: 0,
			bits: 0,
			ebsp,
			zeros: 0,
			epb: 0,
		}
	}

	fn next_byte(&mut self) -> Result<()> {
		let (&byte, rest) = self.data.split_first().ok_or(Error::Eof)?;
		self.data = rest;
		if self.ebsp && self.zeros >= 2 {
			match byte {
				0x03 => {
					// 7.4.1: only 0x00 to 0x03 follow an emulation prevention byte.
					if rest.first().is_some_and(|&next| next > 0x03) {
						return Err(Error::Invalid("emulation prevention byte before 0x04 or more"));
					}
					self.epb += 1;
					self.zeros = 0;
					return self.next_byte();
				}
				// 7.4.1: emulation prevention keeps a start code out of the payload.
				0x00..=0x02 => return Err(Error::Invalid("start code in a NAL unit payload")),
				_ => {}
			}
		}
		self.zeros = if byte == 0 { self.zeros.saturating_add(1) } else { 0 };
		self.byte = byte;
		self.bits = 8;
		Ok(())
	}

	/// Reads one bit.
	pub fn read_bit(&mut self) -> Result<bool> {
		if self.bits == 0 {
			self.next_byte()?;
		}
		self.bits -= 1;
		Ok(self.byte >> self.bits & 1 == 1)
	}

	/// Reads `n` bits, up to 32, as an unsigned integer: `u(n)`.
	pub fn read_bits<U: TryFrom<u32>>(&mut self, n: u32) -> Result<U> {
		if n > 32 {
			return Err(Error::Invalid("read of more than 32 bits"));
		}
		let mut out = 0u64;
		let mut left = n;
		while left > 0 {
			if self.bits == 0 {
				self.next_byte()?;
			}
			let take = left.min(self.bits);
			let chunk = (self.byte >> (self.bits - take)) & (0xff >> (8 - take));
			out = out << take | u64::from(chunk);
			self.bits -= take;
			left -= take;
		}
		let out = out as u32;
		U::try_from(out).map_err(|_| Error::Fit(out.into()))
	}

	/// Skips `n` bits.
	pub fn skip_bits(&mut self, mut n: usize) -> Result<()> {
		while n > 0 {
			let step = n.min(32);
			self.read_bits::<u32>(step as u32)?;
			n -= step;
		}
		Ok(())
	}

	/// Reads an unsigned exp-Golomb code: `ue(v)`.
	pub fn read_ue<U: TryFrom<u32>>(&mut self) -> Result<U> {
		let mut zeros = 0;
		while !self.read_bit()? {
			zeros += 1;
			if zeros > 32 {
				return Err(Error::Golomb);
			}
		}
		let value = (1u64 << zeros) - 1 + u64::from(self.read_bits::<u32>(zeros)?);
		let value = u32::try_from(value).map_err(|_| Error::Golomb)?;
		U::try_from(value).map_err(|_| Error::Fit(value.into()))
	}

	/// Reads `ue(v)` and checks it lies in `min..=max`.
	pub fn read_ue_bounded<U: TryFrom<u32>>(&mut self, min: u32, max: u32) -> Result<U> {
		let value = self.read_ue::<u32>()?;
		if !(min..=max).contains(&value) {
			return Err(Error::Range {
				value: value.into(),
				min: min.into(),
				max: max.into(),
			});
		}
		U::try_from(value).map_err(|_| Error::Fit(value.into()))
	}

	/// Reads `ue(v)` and checks it is at most `max`.
	pub fn read_ue_max<U: TryFrom<u32>>(&mut self, max: u32) -> Result<U> {
		self.read_ue_bounded(0, max)
	}

	/// Reads a signed exp-Golomb code: `se(v)` (9.1.1).
	pub fn read_se<U: TryFrom<i32>>(&mut self) -> Result<U> {
		// Widened, since code numbers from 2^31 up are in range too.
		let code = i64::from(self.read_ue::<u32>()?);
		let value = if code % 2 == 0 { -(code / 2) } else { code / 2 + 1 };
		let value = i32::try_from(value).map_err(|_| Error::Fit(value))?;
		U::try_from(value).map_err(|_| Error::Fit(value.into()))
	}

	/// Reads `se(v)` and checks it lies in `min..=max`.
	pub fn read_se_bounded<U: TryFrom<i32>>(&mut self, min: i32, max: i32) -> Result<U> {
		let value = self.read_se::<i32>()?;
		if !(min..=max).contains(&value) {
			return Err(Error::Range {
				value: value.into(),
				min: min.into(),
				max: max.into(),
			});
		}
		U::try_from(value).map_err(|_| Error::Fit(value.into()))
	}

	/// The bits not yet read, emulation prevention bytes ahead included.
	pub fn num_bits_left(&self) -> usize {
		self.data.len() * 8 + self.bits as usize
	}

	/// The emulation prevention bytes dropped so far.
	pub fn num_epb(&self) -> usize {
		self.epb
	}

	/// Whether the bits ahead hold more than the RBSP's stop bit and its zero padding:
	/// `more_rbsp_data()` (7.2).
	pub fn has_more_rbsp_data(&self) -> bool {
		// The stop bit is the last one bit, so data lies ahead exactly when a one follows the next
		// bit, whatever that bit is; with no one after it there is no stop bit to end the data.
		let mut ahead = self.clone();
		if ahead.read_bit().is_err() {
			return false;
		}
		if ahead.byte & ((1u16 << ahead.bits) - 1) as u8 != 0 {
			return true;
		}
		while ahead.next_byte().is_ok() {
			if ahead.byte != 0 {
				return true;
			}
		}
		false
	}

	/// Reads `rbsp_trailing_bits()` (7.3.2.11), refusing anything after them but zero bytes.
	pub fn finish(mut self) -> Result<()> {
		if !self.read_bit()? {
			return Err(Error::Invalid("rbsp_stop_one_bit"));
		}
		let padding = self.byte & ((1u16 << self.bits) - 1) as u8;
		if padding != 0 || self.data.iter().any(|&byte| byte != 0) {
			return Err(Error::Invalid("data after rbsp_trailing_bits"));
		}
		Ok(())
	}

	/// Whether the next bit starts a byte.
	pub fn byte_aligned(&self) -> bool {
		self.bits == 0
	}
}

/// Writes a NAL unit: an Annex B start code and header, then its payload with an emulation
/// prevention byte (7.4.1) inserted wherever the RBSP would otherwise hold a start code.
pub(crate) struct NalWriter<'a> {
	out: &'a mut Vec<u8>,
	/// The partial byte, its written bits the high `bits` ones.
	byte: u8,
	bits: u32,
	/// Zero payload bytes in a row just written.
	zeros: u8,
}

impl<'a> NalWriter<'a> {
	/// Starts a NAL unit of `nal_type` with `ref_idc` at the end of `out`.
	pub fn new(out: &'a mut Vec<u8>, ref_idc: u8, nal_type: u8) -> Self {
		out.extend_from_slice(&[0, 0, 0, 1, (ref_idc & 0b11) << 5 | (nal_type & 0b1_1111)]);
		Self {
			out,
			byte: 0,
			bits: 0,
			zeros: 0,
		}
	}

	fn push(&mut self, byte: u8) {
		if self.zeros >= 2 && byte <= 0x03 {
			self.out.push(0x03);
			self.zeros = 0;
		}
		self.zeros = if byte == 0 { self.zeros + 1 } else { 0 };
		self.out.push(byte);
	}

	pub fn write_bit(&mut self, bit: bool) {
		self.byte |= u8::from(bit) << (7 - self.bits);
		self.bits += 1;
		if self.bits == 8 {
			let byte = self.byte;
			self.push(byte);
			self.byte = 0;
			self.bits = 0;
		}
	}

	/// Writes the low `n` bits of `value`, up to 32: `u(n)`.
	pub fn write_u<T: Into<u32>>(&mut self, n: u32, value: T) -> Result<()> {
		if n > 32 {
			return Err(Error::Invalid("write of more than 32 bits"));
		}
		let value = value.into();
		for bit in (0..n).rev() {
			self.write_bit(value >> bit & 1 == 1);
		}
		Ok(())
	}

	/// Writes an unsigned exp-Golomb code: `ue(v)`.
	pub fn write_ue<T: Into<u32>>(&mut self, value: T) -> Result<()> {
		let code = u64::from(value.into()) + 1;
		let len = 64 - code.leading_zeros();
		for _ in 1..len {
			self.write_bit(false);
		}
		for bit in (0..len).rev() {
			self.write_bit(code >> bit & 1 == 1);
		}
		Ok(())
	}

	/// Writes a signed exp-Golomb code: `se(v)`.
	pub fn write_se<T: Into<i32>>(&mut self, value: T) -> Result<()> {
		let value = i64::from(value.into());
		let code = if value <= 0 { -2 * value } else { 2 * value - 1 };
		self.write_ue(u32::try_from(code).map_err(|_| Error::Fit(value))?)
	}

	/// Whether the next bit starts a byte.
	pub fn aligned(&self) -> bool {
		self.bits == 0
	}

	/// Pads the partial byte with zeros and returns how many bits that took.
	pub fn flush(&mut self) -> u8 {
		if self.bits == 0 {
			return 0;
		}
		let padding = 8 - self.bits;
		let byte = self.byte;
		self.push(byte);
		self.byte = 0;
		self.bits = 0;
		padding as u8
	}
}

/// The RBSP of a NAL unit payload: the payload with its emulation prevention bytes (7.4.1)
/// removed, borrowed when it has none.
pub fn unescape(payload: &[u8]) -> Cow<'_, [u8]> {
	let mut zeros = 0;
	let first = payload.iter().position(|&byte| {
		let epb = zeros >= 2 && byte == 0x03;
		zeros = if byte == 0 { zeros + 1 } else { 0 };
		epb
	});
	let Some(first) = first else {
		return Cow::Borrowed(payload);
	};

	let mut out = Vec::with_capacity(payload.len());
	out.extend_from_slice(&payload[..first]);
	let mut zeros = 0;
	for &byte in &payload[first + 1..] {
		if zeros >= 2 && byte == 0x03 {
			zeros = 0;
			continue;
		}
		zeros = if byte == 0 { zeros + 1 } else { 0 };
		out.push(byte);
	}
	Cow::Owned(out)
}

/// Appends `rbsp` to `out` as a NAL unit payload, inserting an emulation prevention byte
/// (7.4.1) wherever it would otherwise hold a start code.
pub fn escape(rbsp: &[u8], out: &mut Vec<u8>) {
	let mut zeros = 0;
	for &byte in rbsp {
		if zeros >= 2 && byte <= 0x03 {
			out.push(0x03);
			zeros = 0;
		}
		zeros = if byte == 0 { zeros + 1 } else { 0 };
		out.push(byte);
	}
}

#[cfg(test)]
pub(crate) fn exp_golomb(code: u32) -> Vec<u8> {
	let value = u128::from(code) + 1;
	let bits = 128 - value.leading_zeros() as usize;
	let len = 2 * bits - 1;
	let aligned = value << (128 - len);
	aligned.to_be_bytes()[..len.div_ceil(8)].to_vec()
}

#[cfg(test)]
mod tests {
	use super::*;

	/// 9.1.1: every code number up to the largest maps to its signed value,
	/// those from 2^31 up included.
	#[test]
	fn signed_codes_keep_their_sign() {
		let read = |code| BitReader::new(&exp_golomb(code)).read_se::<i32>();
		for (code, value) in [
			(0, 0),
			(1, 1),
			(2, -1),
			((1 << 31) - 1, 1 << 30),
			(1 << 31, -(1 << 30)),
			(u32::MAX - 1, i32::MIN + 1),
		] {
			assert_eq!(read(code), Ok(value), "code {code}");
		}
	}

	/// The largest code number reads, and one bit longer is refused.
	#[test]
	fn golomb_codes_stop_at_32_bits() {
		assert_eq!(BitReader::new(&exp_golomb(u32::MAX)).read_ue::<u32>(), Ok(u32::MAX));
		// One past the largest, and a 33-bit prefix.
		let past = [0, 0, 0, 0, 0x80, 0, 0, 0, 0x80];
		assert_eq!(BitReader::new(&past).read_ue::<u32>(), Err(Error::Golomb));
		let long = [0, 0, 0, 0, 0x40, 0, 0, 0, 0, 0];
		assert_eq!(BitReader::new(&long).read_ue::<u32>(), Err(Error::Golomb));
	}

	#[test]
	fn reads_span_bytes() {
		let mut r = BitReader::new(&[0b1010_1100, 0b0011_1111, 0xff, 0xff, 0xff]);
		assert_eq!(r.read_bits::<u8>(3), Ok(0b101));
		assert_eq!(r.read_bits::<u16>(9), Ok(0b0_1100_0011));
		assert_eq!(r.read_bits::<u32>(28), Ok(0xfff_ffff));
		assert_eq!(r.read_bit(), Err(Error::Eof));
	}

	#[test]
	fn emulation_prevention_is_dropped_only_from_payloads() {
		let payload = [0x00, 0x00, 0x03, 0x01];
		assert_eq!(BitReader::ebsp(&payload).read_bits::<u32>(24), Ok(0x000001));
		assert_eq!(BitReader::new(&payload).read_bits::<u32>(24), Ok(0x000003));
		let start_code = [0x00, 0x00, 0x01];
		assert_eq!(
			BitReader::ebsp(&start_code).read_bits::<u32>(24),
			Err(Error::Invalid("start code in a NAL unit payload"))
		);
		assert_eq!(BitReader::new(&start_code).read_bits::<u32>(24), Ok(1));
		// Nothing but 0x00 to 0x03 follows an emulation prevention byte, though it may end the data.
		assert!(BitReader::ebsp(&[0x00, 0x00, 0x03, 0x04]).read_bits::<u32>(24).is_err());
		assert_eq!(BitReader::ebsp(&[0x00, 0x00, 0x03]).read_bits::<u32>(16), Ok(0));
	}

	#[test]
	fn the_stop_bit_ends_the_data() {
		// A one bit, then the stop bit and padding, then a trailing zero byte.
		let mut r = BitReader::new(&[0b1100_0000, 0x00]);
		assert!(r.has_more_rbsp_data());
		r.read_bit().unwrap();
		assert!(!r.has_more_rbsp_data());
		// A set bit a byte past the stop bit's candidate is still data.
		let r = BitReader::new(&[0b1000_0000, 0x01]);
		assert!(r.has_more_rbsp_data());
		// A zero bit with the stop bit after it is data, but with no stop bit at all it is not.
		assert!(BitReader::new(&[0b0100_0000]).has_more_rbsp_data());
		assert!(!BitReader::new(&[0x00, 0x00]).has_more_rbsp_data());
	}

	#[test]
	fn finish_wants_only_the_trailing_bits() {
		let finish = |data: &[u8]| {
			let mut r = BitReader::new(data);
			r.read_bit().unwrap();
			r.finish()
		};
		assert_eq!(finish(&[0b1100_0000, 0x00, 0x00]), Ok(()));
		assert!(finish(&[0b1000_0000]).is_err(), "no stop bit");
		assert!(finish(&[0b1101_0000]).is_err(), "data in the padding");
		assert!(finish(&[0b1100_0000, 0x00, 0x01]).is_err(), "data after the padding");
	}

	#[test]
	fn escaping_round_trips() {
		let payload = [
			0x4d, 0x00, 0x00, 0x03, 0x00, 0x00, 0x03, 0x00, 0x01, 0x00, 0x00, 0x03, 0x03,
		];
		let rbsp = unescape(&payload);
		assert_eq!(*rbsp, [0x4d, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x03]);
		let mut escaped = Vec::new();
		escape(&rbsp, &mut escaped);
		assert_eq!(escaped, payload);
		assert!(matches!(unescape(&[1, 2, 3]), Cow::Borrowed(_)));
	}

	/// Every code number written reads back, across the emulation prevention the writer adds.
	#[test]
	fn written_codes_read_back() {
		let values = [0, 1, 2, 3, 254, 255, 65_535, 1 << 31, u32::MAX - 1, u32::MAX];
		let mut out = Vec::new();
		let mut w = NalWriter::new(&mut out, 3, 7);
		for value in values {
			w.write_ue(value).unwrap();
			w.write_u(16, 0u32).unwrap();
		}
		w.flush();
		let mut r = BitReader::ebsp(&out[5..]);
		for value in values {
			assert_eq!(r.read_ue::<u32>(), Ok(value));
			assert_eq!(r.read_bits::<u32>(16), Ok(0));
		}
	}
}
