use crate::{Error, Result};

/// kodecs-h264's reader, whose exp-Golomb and emulation prevention syntax H.265 shares, kept out
/// of this crate's API so that replacing it is no breaking change here.
#[derive(Clone)]
pub(crate) struct BitReader<'a>(kodecs_h264::BitReader<'a>);

/// This crate's error for one the reader returns.
fn error(err: kodecs_h264::Error) -> Error {
	match err {
		kodecs_h264::Error::Eof => Error::Eof,
		kodecs_h264::Error::Golomb => Error::Golomb,
		kodecs_h264::Error::Range { value, min, max } => Error::Range { value, min, max },
		kodecs_h264::Error::Fit(value) => Error::Fit(value),
		kodecs_h264::Error::Invalid(what) => Error::Invalid(what),
		kodecs_h264::Error::Unsupported(what) => Error::Unsupported(what),
		// The reader returns none of the H.264 parser's own errors.
		_ => Error::Invalid("bitstream"),
	}
}

impl<'a> BitReader<'a> {
	/// Reads RBSP bytes, which carry no emulation prevention.
	#[cfg(test)]
	pub fn new(rbsp: &'a [u8]) -> Self {
		Self(kodecs_h264::BitReader::new(rbsp))
	}

	/// Reads a NAL unit payload, dropping its emulation prevention bytes.
	pub fn ebsp(payload: &'a [u8]) -> Self {
		Self(kodecs_h264::BitReader::ebsp(payload))
	}

	pub fn read_bit(&mut self) -> Result<bool> {
		self.0.read_bit().map_err(error)
	}

	pub fn read_bits<U: TryFrom<u32>>(&mut self, n: u32) -> Result<U> {
		self.0.read_bits(n).map_err(error)
	}

	pub fn skip_bits(&mut self, n: usize) -> Result<()> {
		self.0.skip_bits(n).map_err(error)
	}

	pub fn read_ue<U: TryFrom<u32>>(&mut self) -> Result<U> {
		self.0.read_ue().map_err(error)
	}

	pub fn read_ue_bounded<U: TryFrom<u32>>(&mut self, min: u32, max: u32) -> Result<U> {
		self.0.read_ue_bounded(min, max).map_err(error)
	}

	pub fn read_ue_max<U: TryFrom<u32>>(&mut self, max: u32) -> Result<U> {
		self.0.read_ue_max(max).map_err(error)
	}

	pub fn read_se_bounded<U: TryFrom<i32>>(&mut self, min: i32, max: i32) -> Result<U> {
		self.0.read_se_bounded(min, max).map_err(error)
	}

	/// The RBSP bits not yet read.
	pub fn num_bits_left(&self) -> usize {
		self.0.num_bits_left()
	}

	/// The emulation prevention bytes dropped so far.
	pub fn num_epb(&self) -> usize {
		self.0.num_epb()
	}

	pub fn byte_aligned(&self) -> bool {
		self.0.byte_aligned()
	}

	/// `more_rbsp_data()` (7.2): whether a set bit follows the next one, so the next is not the
	/// stop bit. Without any set bit there is no stop bit, and so no data either.
	pub fn has_more_rbsp_data(&self) -> bool {
		let mut ahead = self.clone();
		if ahead.read_bit().is_err() {
			return false;
		}
		while !ahead.byte_aligned() {
			match ahead.read_bit() {
				Ok(true) => return true,
				Ok(false) => {}
				Err(_) => return false,
			}
		}
		while let Ok(byte) = ahead.read_bits::<u8>(8) {
			if byte != 0 {
				return true;
			}
		}
		false
	}

	/// Reads `rbsp_trailing_bits()` (7.3.2.11), refusing anything after them but zero bytes.
	pub fn finish(self) -> Result<()> {
		self.0.finish().map_err(error)
	}
}

/// `Ceil(Log2(n))`, the width of a fixed-length index into `n` entries.
pub(crate) fn ceil_log2(n: u32) -> u32 {
	match n {
		0 | 1 => 0,
		n => 32 - (n - 1).leading_zeros(),
	}
}

/// Skips `*_extension_data_flag` bits, which decoders ignore (7.4.3), then reads the trailing
/// bits: everything before the last set bit, the stop bit, is extension data.
pub(crate) fn finish_with_extension_data(mut r: BitReader) -> Result<()> {
	let mut ahead = r.clone();
	let (mut read, mut data) = (0usize, None);
	while ahead.num_bits_left() > 0 {
		if ahead.read_bit()? {
			data = Some(read);
		}
		read += 1;
	}
	r.skip_bits(data.ok_or(Error::Invalid("rbsp_stop_one_bit"))?)?;
	r.finish()
}

/// Reads a `ue(v)` of at most `max`, refusing a larger one when `check` is set and otherwise
/// clamping it to `max`.
pub(crate) fn ue_max<U: TryFrom<u32>>(r: &mut BitReader, max: u32, check: bool) -> Result<U> {
	let value = match check {
		true => r.read_ue_max(max)?,
		false => r.read_ue::<u32>()?.min(max),
	};
	U::try_from(value).map_err(|_| Error::Fit(value.into()))
}

/// Fails with [`Error::Invalid`] naming `field` unless `valid`.
pub(crate) fn ensure(valid: bool, field: &'static str) -> Result<()> {
	match valid {
		true => Ok(()),
		false => Err(Error::Invalid(field)),
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn index_widths() {
		for (n, bits) in [(0, 0), (1, 0), (2, 1), (3, 2), (4, 2), (5, 3), (64, 6), (65, 7)] {
			assert_eq!(ceil_log2(n), bits, "{n}");
		}
	}

	#[test]
	fn more_data_needs_a_set_bit_past_the_next() {
		let more = |data: &[u8], skip: usize| {
			let mut r = BitReader::new(data);
			r.skip_bits(skip).unwrap();
			r.has_more_rbsp_data()
		};
		// The stop bit next, then only zeros.
		assert!(!more(&[0b1000_0000, 0x00], 0));
		assert!(!more(&[0b0100_0000], 1));
		// Data before the stop bit, in the same byte and in a later one.
		assert!(more(&[0b0100_0000], 0));
		assert!(more(&[0b1000_0000, 0x01], 0));
		// Zeros with no stop bit at all.
		assert!(!more(&[0x00, 0x00], 0));
		assert!(!more(&[], 0));
	}

	#[test]
	fn extension_data_runs_to_the_stop_bit() {
		let finish = |data: &[u8]| finish_with_extension_data(BitReader::new(data));
		assert_eq!(finish(&[0b1011_0000, 0x00]), Ok(()));
		assert_eq!(finish(&[0x80]), Ok(()));
		assert_eq!(finish(&[0x00, 0x00]), Err(Error::Invalid("rbsp_stop_one_bit")));
		assert_eq!(finish(&[]), Err(Error::Invalid("rbsp_stop_one_bit")));
	}
}
