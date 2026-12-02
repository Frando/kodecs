use kodecs_h264::BitReader;

use crate::{Error, Result};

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
	Ok(r.finish()?)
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
	fn extension_data_runs_to_the_stop_bit() {
		let finish = |data: &[u8]| finish_with_extension_data(BitReader::new(data));
		assert_eq!(finish(&[0b1011_0000, 0x00]), Ok(()));
		assert_eq!(finish(&[0x80]), Ok(()));
		assert_eq!(finish(&[0x00, 0x00]), Err(Error::Invalid("rbsp_stop_one_bit")));
		assert_eq!(finish(&[]), Err(Error::Invalid("rbsp_stop_one_bit")));
	}
}
