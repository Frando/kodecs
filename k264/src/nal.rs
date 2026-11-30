use std::borrow::Cow;
use std::io::Cursor;

use crate::{Error, Result};

/// `nal_unit_type` (Table 7-1).
#[derive(Debug, PartialEq, Eq, Clone, Copy, Hash)]
#[non_exhaustive]
pub enum NaluType {
	/// A slice of a non-IDR picture.
	Slice,
	/// Slice data partition A.
	SliceDpa,
	/// Slice data partition B.
	SliceDpb,
	/// Slice data partition C.
	SliceDpc,
	/// A slice of an IDR picture.
	SliceIdr,
	/// Supplemental enhancement information.
	Sei,
	/// A sequence parameter set.
	Sps,
	/// A picture parameter set.
	Pps,
	/// An access unit delimiter.
	AuDelimiter,
	/// The end of a sequence.
	SeqEnd,
	/// The end of the stream.
	StreamEnd,
	/// Filler data.
	FillerData,
	/// A sequence parameter set extension.
	SpsExt,
	/// A prefix NAL unit.
	PrefixUnit,
	/// A subset sequence parameter set.
	SubsetSps,
	/// A depth parameter set.
	DepthSps,
	/// A slice of an auxiliary coded picture without partitioning.
	SliceAux,
	/// A coded slice extension.
	SliceExt,
	/// A coded slice extension for a depth view component.
	SliceDepth,
	/// A type the specification reserves: 17, 18, 22, or 23.
	Reserved(u8),
	/// A type the specification leaves unspecified: 0 or 24 to 31.
	Unspecified(u8),
}

impl NaluType {
	/// The type a NAL unit header's low five bits name.
	pub fn new(nal_unit_type: u8) -> Self {
		match nal_unit_type & 0x1f {
			1 => Self::Slice,
			2 => Self::SliceDpa,
			3 => Self::SliceDpb,
			4 => Self::SliceDpc,
			5 => Self::SliceIdr,
			6 => Self::Sei,
			7 => Self::Sps,
			8 => Self::Pps,
			9 => Self::AuDelimiter,
			10 => Self::SeqEnd,
			11 => Self::StreamEnd,
			12 => Self::FillerData,
			13 => Self::SpsExt,
			14 => Self::PrefixUnit,
			15 => Self::SubsetSps,
			16 => Self::DepthSps,
			19 => Self::SliceAux,
			20 => Self::SliceExt,
			21 => Self::SliceDepth,
			reserved @ (17 | 18 | 22 | 23) => Self::Reserved(reserved),
			unspecified => Self::Unspecified(unspecified),
		}
	}

	/// The `nal_unit_type` value.
	pub fn value(self) -> u8 {
		match self {
			Self::Slice => 1,
			Self::SliceDpa => 2,
			Self::SliceDpb => 3,
			Self::SliceDpc => 4,
			Self::SliceIdr => 5,
			Self::Sei => 6,
			Self::Sps => 7,
			Self::Pps => 8,
			Self::AuDelimiter => 9,
			Self::SeqEnd => 10,
			Self::StreamEnd => 11,
			Self::FillerData => 12,
			Self::SpsExt => 13,
			Self::PrefixUnit => 14,
			Self::SubsetSps => 15,
			Self::DepthSps => 16,
			Self::SliceAux => 19,
			Self::SliceExt => 20,
			Self::SliceDepth => 21,
			Self::Reserved(value) | Self::Unspecified(value) => value,
		}
	}

	/// Whether the NAL unit holds a slice header [`crate::Parser::parse_slice_header`] reads.
	pub fn is_slice(self) -> bool {
		matches!(self, Self::Slice | Self::SliceDpa | Self::SliceIdr)
	}
}

impl From<u8> for NaluType {
	fn from(nal_unit_type: u8) -> Self {
		Self::new(nal_unit_type)
	}
}

/// A NAL unit header (7.3.1), without the extensions of types 14, 20, and 21.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NaluHeader {
	/// `nal_ref_idc`: zero when the NAL unit is not used for reference.
	pub ref_idc: u8,
	/// `nal_unit_type`.
	pub type_: NaluType,
	/// `IdrPicFlag`: whether the NAL unit is a slice of an IDR picture.
	pub idr_pic_flag: bool,
}

impl NaluHeader {
	/// Parses the header byte that opens a NAL unit.
	pub fn new(byte: u8) -> Self {
		let type_ = NaluType::new(byte);
		Self {
			ref_idc: (byte >> 5) & 0b11,
			type_,
			idr_pic_flag: type_ == NaluType::SliceIdr,
		}
	}

	/// The header's length in bytes.
	#[expect(clippy::len_without_is_empty, reason = "a header is never empty")]
	pub fn len(&self) -> usize {
		1
	}

	/// Whether the NAL unit ends a sequence or the stream, holding nothing after its header.
	pub fn is_end(&self) -> bool {
		matches!(self.type_, NaluType::SeqEnd | NaluType::StreamEnd)
	}
}

/// One NAL unit, borrowed from or owning its bytes.
#[derive(Debug, Clone)]
pub struct Nalu<'a> {
	/// The parsed header.
	pub header: NaluHeader,
	/// The bytes holding the NAL unit, from its start code when it had one.
	pub data: Cow<'a, [u8]>,
	/// The NAL unit's length, header included.
	pub size: usize,
	/// Where the NAL unit's header starts in `data`.
	pub offset: usize,
}

impl<'a> Nalu<'a> {
	/// A NAL unit already split from its stream: `nal` opens with the header byte.
	pub fn new(nal: &'a [u8]) -> Result<Self> {
		let &byte = nal.first().ok_or(Error::Eof)?;
		Ok(Self {
			header: NaluHeader::new(byte),
			data: Cow::Borrowed(nal),
			size: nal.len(),
			offset: 0,
		})
	}

	/// Finds the next Annex B NAL unit at or after the cursor and moves the cursor to its header.
	pub fn next(cursor: &mut Cursor<&'a [u8]>) -> Result<Self> {
		let stream: &'a [u8] = cursor.get_ref();
		let pos = usize::try_from(cursor.position()).map_err(|_| Error::NoStartCode)?;
		let rest = stream.get(pos..).ok_or(Error::NoStartCode)?;
		let found = find_start_code(rest).ok_or(Error::NoStartCode)?;

		// A zero before the start code makes it the four-byte form.
		let mut start = pos + found;
		if start > 0 && stream[start - 1] == 0 {
			start -= 1;
		}
		let header_at = pos + found + 3;
		cursor.set_position(header_at as u64);

		let &byte = stream.get(header_at).ok_or(Error::Eof)?;
		let header = NaluHeader::new(byte);

		// The NAL unit runs to the next start code, less any trailing_zero_8bits before it.
		let after = &stream[header_at..];
		let mut size = find_start_code(after).unwrap_or(after.len());
		while size > 0 && after[size - 1] == 0 {
			size -= 1;
		}
		if header.is_end() {
			size = header.len();
		}
		if size < header.len() {
			return Err(Error::Eof);
		}

		Ok(Self {
			header,
			data: Cow::Borrowed(&stream[start..header_at + size]),
			size,
			offset: header_at - start,
		})
	}

	/// The NAL unit's payload, after its header.
	pub fn payload(&self) -> &[u8] {
		&self.as_ref()[self.header.len()..]
	}

	/// Copies the bytes, so the NAL unit outlives its stream.
	pub fn into_owned(self) -> Nalu<'static> {
		Nalu {
			header: self.header,
			size: self.size,
			offset: self.offset,
			data: Cow::Owned(self.data.into_owned()),
		}
	}
}

impl AsRef<[u8]> for Nalu<'_> {
	/// The NAL unit, header included and start code excluded.
	fn as_ref(&self) -> &[u8] {
		&self.data[self.offset..self.offset + self.size]
	}
}

fn find_start_code(data: &[u8]) -> Option<usize> {
	data.windows(3).position(|window| window == [0, 0, 1])
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn every_type_round_trips() {
		for value in 0..32 {
			assert_eq!(NaluType::new(value).value(), value);
		}
	}

	#[test]
	fn annex_b_splits_on_start_codes() {
		let stream = [0, 0, 0, 1, 0x67, 1, 2, 0, 0, 0, 1, 0x68, 3, 0, 0, 1, 0x65, 4, 5, 0];
		let mut cursor = Cursor::new(&stream[..]);
		let sps = Nalu::next(&mut cursor).unwrap();
		assert_eq!(sps.header.type_, NaluType::Sps);
		assert_eq!(sps.as_ref(), [0x67, 1, 2]);
		assert_eq!(sps.data.as_ref(), [0, 0, 0, 1, 0x67, 1, 2]);
		let pps = Nalu::next(&mut cursor).unwrap();
		assert_eq!(pps.as_ref(), [0x68, 3]);
		let idr = Nalu::next(&mut cursor).unwrap();
		assert!(idr.header.idr_pic_flag);
		assert_eq!(idr.payload(), [4, 5]);
		assert_eq!(Nalu::next(&mut cursor).unwrap_err(), Error::NoStartCode);
	}

	/// A start code with nothing after it is an error, not a panic.
	#[test]
	fn a_trailing_start_code_is_refused() {
		let mut cursor = Cursor::new(&[0, 0, 1][..]);
		assert_eq!(Nalu::next(&mut cursor).unwrap_err(), Error::Eof);
		let mut cursor = Cursor::new(&[0, 0, 1, 0, 0, 1][..]);
		assert!(Nalu::next(&mut cursor).is_err());
	}
}
