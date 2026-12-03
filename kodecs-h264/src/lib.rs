#![warn(missing_docs)]

//! H.264 bitstream syntax: NAL units, sequence parameter sets with their VUI and HRD,
//! picture parameter sets, and slice headers, read and written.
//!
//! Section numbers refer to ITU-T H.264 (08/2024). The parsing and writing started as
//! [discord/cros-codecs](https://github.com/discord/cros-codecs) (BSD-3-Clause), a fork of
//! ChromiumOS's cros-codecs, and was made to refuse malformed input with an [`Error`] instead
//! of panicking, since a bitstream is untrusted.
//!
//! ```
//! // libx264's Constrained Baseline SPS for 64x64 pictures at 30 fps.
//! let sps = kodecs_h264::Sps::parse(&[
//!     0x67, 0x42, 0xc0, 0x0a, 0xd9, 0x04, 0x26, 0xc0, 0x44, 0x00, 0x00, 0x03, 0x00, 0x04, 0x00, 0x00, 0x03, 0x00,
//!     0xf0, 0x3c, 0x48, 0x99, 0x20,
//! ])?;
//! assert_eq!((sps.width(), sps.height()), (64, 64));
//! assert!(sps.frame_mbs_only_flag);
//! assert_eq!(sps.vui_parameters.time_scale, 60);
//! # Ok::<(), kodecs_h264::Error>(())
//! ```

mod bits;
mod error;
#[cfg(any(test, fuzzing))]
#[doc(hidden)]
pub mod fuzz;
mod nal;
mod parser;
pub mod syntax;
mod write;

pub use bits::{BitReader, escape, unescape};
pub use error::{Error, Result};
pub use nal::{Nalu, NaluHeader, NaluType};
pub use parser::{
	Field, Hrd, Level, MaxLongTermFrameIdx, Parser, Point, Pps, PpsBuilder, PredWeightTable, Profile, Rect,
	RefPicListModification, RefPicMarking, RefPicMarkingInner, Slice, SliceHeader, SliceHeaderBuilder, SliceType, Sps,
	SpsBuilder, Vui,
};

#[cfg(test)]
mod tests {
	use std::io::Cursor;

	use super::*;

	/// The streams under `tests/data`, from libx264 and openh264.
	pub(crate) const FIXTURES: [&str; 6] = [
		"bframes_64x64_pattern_30f.h264",
		"idr_64x64_blue_2f.h264",
		"main_64x64_yellow_5f.h264",
		"main_poc0_64x64_pattern_5f.h264",
		"seq_100x66_pattern_5f.h264",
		"seq_64x64_pattern_5f.h264",
	];

	/// Every slice of every fixture parses, against the parameter sets before it.
	#[test]
	fn fixtures_parse() {
		for name in FIXTURES {
			let data = std::fs::read(format!("{}/tests/data/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
			let mut parser = Parser::default();
			let mut cursor = Cursor::new(&data[..]);
			let mut slices = 0;
			while let Ok(nalu) = Nalu::next(&mut cursor) {
				match nalu.header.type_ {
					NaluType::Sps => drop(parser.parse_sps(&nalu).unwrap()),
					NaluType::Pps => drop(parser.parse_pps(&nalu).unwrap()),
					kind if kind.is_slice() => {
						parser.parse_slice_header(nalu).unwrap();
						slices += 1;
					}
					_ => {}
				}
			}
			assert!(slices > 0, "{name} holds slices");
		}
	}
}
