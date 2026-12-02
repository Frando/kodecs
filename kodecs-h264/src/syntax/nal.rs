//! NAL unit framing (7.3.1 and Annex B).

#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

use super::Error;

/// A borrowed NAL unit without its start code or transport padding.
#[cfg_attr(verus_keep_ghost, verus_verify)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Nalu<'a> {
	/// The reference indication and unit type from the first byte.
	pub header: NaluHeader,
	/// The escaped payload following the header byte.
	pub payload: &'a [u8],
}

/// The one-byte header of a NAL unit (7.3.1).
#[cfg_attr(verus_keep_ghost, verus_verify)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NaluHeader {
	/// Reference indication in bits 5 and 6.
	pub ref_idc: u8,
	/// NAL unit type in the low five bits.
	pub unit_type: u8,
}

#[cfg_attr(verus_keep_ghost, verus_verify)]
impl<'a> Nalu<'a> {
	/// Reads a complete NAL unit, trimming trailing transport padding as in Annex B.
	pub fn new(nal: &'a [u8]) -> Result<Self, Error> {
		let mut end = nal.len();
		#[cfg_attr(verus_keep_ghost, verus_spec(invariant end <= nal.len(), decreases end,))]
		while end > 0 && nal[end - 1] == 0 {
			end -= 1;
		}
		if end == 0 || nal[0] & 0x80 != 0 {
			return Err(Error::Range);
		}
		let unit_type = nal[0] & 0x1f;
		// end_of_seq_rbsp() and end_of_stream_rbsp() contain no syntax (7.3.2.5-6).
		if (unit_type == 10 || unit_type == 11) && end != 1 {
			return Err(Error::Range);
		}
		Ok(Self {
			header: NaluHeader {
				ref_idc: (nal[0] >> 5) & 3,
				unit_type,
			},
			payload: &nal[1..end],
		})
	}

	/// Takes one Annex B unit and advances past it, including when its header is invalid.
	#[cfg_attr(verus_keep_ghost, verus_spec(
        ensures final(stream).len() == 0 || final(stream).len() < old(stream).len(),
    ))]
	pub fn next(stream: &mut &'a [u8]) -> Result<Option<Self>, Error> {
		let bytes = *stream;
		let Some(start) = start_code(bytes) else {
			*stream = &[];
			return Ok(None);
		};
		let body = &bytes[start + 3..];
		let end = start_code(body).unwrap_or(body.len());
		*stream = &body[end..];
		Ok(Some(Self::new(&body[..end])?))
	}
}

/// Index of the first three-byte start code. A preceding zero belongs to the padding.
#[cfg_attr(verus_keep_ghost, verus_verify)]
#[cfg_attr(verus_keep_ghost, verus_spec(r => ensures r matches Some(i) ==> i + 3 <= bytes.len(),))]
fn start_code(bytes: &[u8]) -> Option<usize> {
	let mut i = 0;
	#[cfg_attr(verus_keep_ghost, verus_spec(
        invariant i <= bytes.len(),
        decreases bytes.len() - i,
    ))]
	while bytes.len() - i >= 3 {
		if bytes[i] == 0 && bytes[i + 1] == 0 && bytes[i + 2] == 1 {
			return Some(i);
		}
		i += 1;
	}
	None
}
