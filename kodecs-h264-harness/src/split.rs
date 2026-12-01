//! Splitting an Annex B stream into access units (7.4.1.2.3 and 7.4.1.2.4), so every decoder
//! is fed, and timed on, the same units.

use std::io::Cursor;
use std::ops::Range;

use kodecs_h264::{Nalu, NaluType, Parser, SliceHeader};

use crate::Result;

/// One access unit of an Annex B stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessUnit {
	/// Its bytes in the stream, from its first NAL unit's start code to the next unit's.
	pub range: Range<usize>,
	/// The width and height its picture is output at, as its SPS crops it (7.4.2.1.1), unless
	/// no slice header in it parsed.
	pub size: Option<(usize, usize)>,
}

/// An Annex B stream's access units, in decode order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessUnits(pub Vec<AccessUnit>);

impl AccessUnits {
	/// Each access unit's bytes.
	pub fn iter<'a>(&'a self, stream: &'a [u8]) -> impl Iterator<Item = &'a [u8]> {
		self.0.iter().map(|unit| &stream[unit.range.clone()])
	}
}

/// Splits `stream` into access units.
///
/// A slice header that fails to parse is an error when `strict`; otherwise the slice joins the
/// access unit before it, as a decoder fed a corrupt stream would see it, and a stream in which
/// none parses is one access unit, so a decoder is still fed every byte.
pub fn access_units(stream: &[u8], strict: bool) -> Result<AccessUnits> {
	let mut parser = Parser::default();
	let mut cursor = Cursor::new(stream);
	let mut units = Vec::new();
	let mut start = 0;
	// The first slice of the current access unit's primary picture, once it has one.
	let mut picture: Option<First> = None;
	// The output size of that picture.
	let mut size = None;

	loop {
		let nalu = match Nalu::next(&mut cursor) {
			Ok(nalu) => nalu,
			Err(kodecs_h264::Error::NoStartCode) => break,
			Err(err) if strict => return Err(err.into()),
			// A start code with too few bytes after it: the stream is over.
			Err(_) => break,
		};
		// The start code before the header, with the zero byte of its four-byte form.
		let header = cursor.position() as usize;
		let begin = header - 3 - usize::from(header >= 4 && stream[header - 4] == 0);

		let kind = nalu.header.type_;
		// Parameter sets, delimiters, SEI, and types 14..=18 come before a picture's slices, so
		// after one they open the next access unit (7.4.1.2.3).
		let opens = matches!(
			kind,
			NaluType::Sps | NaluType::Pps | NaluType::AuDelimiter | NaluType::Sei
		) || (14..=18).contains(&kind.value());
		if opens && picture.take().is_some() {
			units.push(AccessUnit {
				range: start..begin,
				size: size.take(),
			});
			start = begin;
		}

		let parsed = match kind {
			NaluType::Sps => parser.parse_sps(&nalu).map(drop),
			NaluType::Pps => parser.parse_pps(&nalu).map(drop),
			kind if kind.is_slice() => parser.parse_slice_header(nalu).map(|slice| {
				// A redundant picture's slices belong to the primary one's access unit.
				if slice.header.redundant_pic_cnt != 0 {
					return;
				}
				let this = First::new(&slice.header, slice.nalu.header.ref_idc, kind == NaluType::SliceIdr);
				match &picture {
					Some(first) if first.differs(&this, &parser) => {
						units.push(AccessUnit {
							range: start..begin,
							size: size.take(),
						});
						start = begin;
					}
					Some(_) => return,
					None => {}
				}
				picture = Some(this);
				size = parser.get_pps(slice.header.pic_parameter_set_id).map(|pps| {
					let rect = pps.sps.visible_rectangle();
					((rect.max.x - rect.min.x) as usize, (rect.max.y - rect.min.y) as usize)
				});
			}),
			_ => Ok(()),
		};
		if let Err(err) = parsed
			&& strict
		{
			return Err(err.into());
		}
	}

	if picture.is_some() {
		units.push(AccessUnit {
			range: start..stream.len(),
			size,
		});
	} else if let Some(last) = units.last_mut() {
		// Trailing NAL units with no picture after them stay with the last one.
		last.range.end = stream.len();
	} else if !strict && !stream.is_empty() {
		units.push(AccessUnit {
			range: 0..stream.len(),
			size: None,
		});
	}
	Ok(AccessUnits(units))
}

/// What 7.4.1.2.4 compares between the first slice of a primary picture and a later one.
struct First {
	frame_num: u16,
	pic_parameter_set_id: u8,
	field_pic_flag: bool,
	bottom_field_flag: bool,
	reference: bool,
	pic_order_cnt_lsb: u16,
	delta_pic_order_cnt_bottom: i32,
	delta_pic_order_cnt: [i32; 2],
	idr: bool,
	idr_pic_id: u16,
}

impl First {
	fn new(header: &SliceHeader, ref_idc: u8, idr: bool) -> Self {
		Self {
			frame_num: header.frame_num,
			pic_parameter_set_id: header.pic_parameter_set_id,
			field_pic_flag: header.field_pic_flag,
			bottom_field_flag: header.bottom_field_flag,
			reference: ref_idc != 0,
			pic_order_cnt_lsb: header.pic_order_cnt_lsb,
			delta_pic_order_cnt_bottom: header.delta_pic_order_cnt_bottom,
			delta_pic_order_cnt: header.delta_pic_order_cnt,
			idr,
			idr_pic_id: header.idr_pic_id,
		}
	}

	/// Whether `next` starts a new primary picture.
	fn differs(&self, next: &Self, parser: &Parser) -> bool {
		let poc_type = parser
			.get_pps(next.pic_parameter_set_id)
			.map(|pps| pps.sps.pic_order_cnt_type);
		self.frame_num != next.frame_num
			|| self.pic_parameter_set_id != next.pic_parameter_set_id
			|| self.field_pic_flag != next.field_pic_flag
			|| self.bottom_field_flag != next.bottom_field_flag
			|| self.reference != next.reference
			|| (poc_type == Some(0)
				&& (self.pic_order_cnt_lsb != next.pic_order_cnt_lsb
					|| self.delta_pic_order_cnt_bottom != next.delta_pic_order_cnt_bottom))
			|| (poc_type == Some(1) && self.delta_pic_order_cnt != next.delta_pic_order_cnt)
			|| self.idr != next.idr
			|| (self.idr && next.idr && self.idr_pic_id != next.idr_pic_id)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn fixture(name: &str) -> Vec<u8> {
		std::fs::read(format!(
			"{}/../kodecs-h264/tests/data/{name}",
			env!("CARGO_MANIFEST_DIR")
		))
		.unwrap()
	}

	/// Each fixture splits into one access unit a picture, which together cover the stream.
	#[test]
	fn fixtures() {
		for (name, pictures) in [
			("bframes_64x64_pattern_30f.h264", 30),
			("idr_64x64_blue_2f.h264", 2),
			("main_64x64_yellow_5f.h264", 5),
			("main_poc0_64x64_pattern_5f.h264", 5),
			("seq_100x66_pattern_5f.h264", 5),
			("seq_64x64_pattern_5f.h264", 5),
		] {
			let stream = fixture(name);
			let units = access_units(&stream, true).unwrap();
			assert_eq!(units.0.len(), pictures, "{name}");
			assert_eq!(units.0.first().unwrap().range.start, 0, "{name}");
			assert_eq!(units.0.last().unwrap().range.end, stream.len(), "{name}");
			for pair in units.0.windows(2) {
				assert_eq!(pair[0].range.end, pair[1].range.start, "{name}");
			}
			assert!(units.0.iter().all(|unit| unit.size.is_some()), "{name}");
		}
	}

	/// A stream whose slices never parse is still one access unit when lenient, so a decoder fed
	/// it sees every byte, and an error when strict.
	#[test]
	fn unparsed() {
		// The fixture without its parameter sets, so no slice header can parse.
		let fixture = fixture("idr_64x64_blue_2f.h264");
		let mut cursor = Cursor::new(&fixture[..]);
		let mut starts = Vec::new();
		while let Ok(nalu) = Nalu::next(&mut cursor) {
			let header = cursor.position() as usize;
			let begin = header - 3 - usize::from(header >= 4 && fixture[header - 4] == 0);
			starts.push((begin, nalu.header.type_));
		}
		let mut stream = Vec::new();
		for (index, &(begin, kind)) in starts.iter().enumerate() {
			let end = starts.get(index + 1).map_or(fixture.len(), |next| next.0);
			if !matches!(kind, NaluType::Sps | NaluType::Pps) {
				stream.extend_from_slice(&fixture[begin..end]);
			}
		}
		assert!(stream.len() < fixture.len());
		let lenient = access_units(&stream, false).unwrap();
		assert_eq!(
			lenient.0,
			[AccessUnit {
				range: 0..stream.len(),
				size: None,
			}]
		);
		assert!(access_units(&stream, true).is_err());
	}
}
