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
	#[cfg_attr(verus_keep_ghost, verus_spec(r => ensures r matches Ok(n) ==> n.payload.len() < max_bytes,))]
	pub fn new(nal: &'a [u8], max_bytes: usize) -> Result<Self, Error> {
		if nal.len() > max_bytes {
			return Err(Error::Budget);
		}
		let mut end = nal.len();
		#[cfg_attr(verus_keep_ghost, verus_spec(invariant end <= nal.len(), decreases end,))]
		while end > 0 && nal[end - 1] == 0 {
			end -= 1;
		}
		if end == 0 || nal[0] & 0x80 != 0 {
			return Err(Error::Range);
		}
		let unit_type = nal[0] & 0x1f;
		let ref_idc = (nal[0] >> 5) & 3;
		if ref_idc == 0 && (unit_type == 7 || unit_type == 8) {
			return Err(Error::Range);
		}
		// end_of_seq_rbsp() and end_of_stream_rbsp() contain no syntax (7.3.2.5-6).
		if (unit_type == 10 || unit_type == 11) && end != 1 {
			return Err(Error::Range);
		}
		Ok(Self {
			header: NaluHeader { ref_idc, unit_type },
			payload: &nal[1..end],
		})
	}

	/// Takes one Annex B unit. All bytes except its three-byte start code count toward the budget.
	/// An invalid header consumes its unit. A budget error discards the remaining stream.
	#[cfg_attr(verus_keep_ghost, verus_spec(r =>
		ensures final(stream).len() == 0 || final(stream).len() < old(stream).len(),
			r matches Ok(Some(n)) ==> n.payload.len() < max_bytes && 3 + final(stream).len() <= old(stream).len(),
	))]
	pub fn next(stream: &mut &'a [u8], max_bytes: usize) -> Result<Option<Self>, Error> {
		let bytes = *stream;
		*stream = &[];
		let Some(start) = start_code(bytes, max_bytes)? else {
			return Ok(None);
		};
		let body = &bytes[start + 3..];
		let remaining = max_bytes - start;
		let end = start_code(body, remaining)?.unwrap_or(body.len());
		*stream = &body[end..];
		Ok(Some(Self::new(&body[..end], remaining)?))
	}
}

/// Searches at most the budget plus three bytes of delimiter lookahead.
#[cfg_attr(verus_keep_ghost, verus_verify)]
#[cfg_attr(verus_keep_ghost, verus_spec(r => ensures
	r matches Ok(Some(i)) ==> i <= max_bytes && i + 3 <= bytes.len(),
	r matches Ok(None) ==> bytes.len() <= max_bytes,
))]
fn start_code(bytes: &[u8], max_bytes: usize) -> Result<Option<usize>, Error> {
	let mut i = 0;
	#[cfg_attr(verus_keep_ghost, verus_spec(
		invariant i <= bytes.len(), i <= max_bytes,
		decreases bytes.len() - i,
	))]
	while bytes.len() - i >= 3 {
		if bytes[i] == 0 && bytes[i + 1] == 0 && bytes[i + 2] == 1 {
			return Ok(Some(i));
		}
		if i == max_bytes {
			return Err(Error::Budget);
		}
		i += 1;
	}
	if bytes.len() > max_bytes {
		return Err(Error::Budget);
	}
	Ok(None)
}
