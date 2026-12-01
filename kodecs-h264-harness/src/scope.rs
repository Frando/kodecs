//! Which streams kodecs-h264 decodes, as `conformance.txt` chose its streams.

use std::io::Cursor;

use kodecs_h264::{Nalu, NaluType, Parser, Sps};

/// Whether `stream` is in kodecs-h264's scope: every SPS Baseline, Main, or High profile, 4:2:0,
/// 8-bit, and frames only; every PPS one slice group; and no slice data partitions.
///
/// A parameter set that fails to parse leaves the stream out, since its scope is unknown.
pub fn in_scope(stream: &[u8]) -> bool {
	let mut parser = Parser::default();
	let mut cursor = Cursor::new(stream);
	// A missing start code, or one with too few bytes after it, ends the stream.
	while let Ok(nalu) = Nalu::next(&mut cursor) {
		let in_scope = match nalu.header.type_ {
			NaluType::Sps => parser.parse_sps(&nalu).is_ok_and(|sps| sps_in_scope(sps)),
			NaluType::Pps => parser
				.parse_pps(&nalu)
				.is_ok_and(|pps| pps.num_slice_groups_minus1 == 0),
			NaluType::SliceDpa | NaluType::SliceDpb | NaluType::SliceDpc => false,
			_ => true,
		};
		if !in_scope {
			return false;
		}
	}
	true
}

fn sps_in_scope(sps: &Sps) -> bool {
	matches!(sps.profile_idc, 66 | 77 | 100)
		&& sps.chroma_format_idc == 1
		&& sps.bit_depth_luma_minus8 == 0
		&& sps.bit_depth_chroma_minus8 == 0
		&& sps.frame_mbs_only_flag
}

#[cfg(test)]
mod tests {
	use super::*;

	const FIXTURES: [&str; 6] = [
		"bframes_64x64_pattern_30f.h264",
		"idr_64x64_blue_2f.h264",
		"main_64x64_yellow_5f.h264",
		"main_poc0_64x64_pattern_5f.h264",
		"seq_100x66_pattern_5f.h264",
		"seq_64x64_pattern_5f.h264",
	];

	fn fixture(name: &str) -> Vec<u8> {
		std::fs::read(format!(
			"{}/../kodecs-h264/tests/data/{name}",
			env!("CARGO_MANIFEST_DIR")
		))
		.unwrap()
	}

	/// The fixture's first SPS.
	fn sps(stream: &[u8]) -> Sps {
		let mut parser = Parser::default();
		let mut cursor = Cursor::new(stream);
		loop {
			let nalu = Nalu::next(&mut cursor).unwrap();
			if nalu.header.type_ == NaluType::Sps {
				return (**parser.parse_sps(&nalu).unwrap()).clone();
			}
		}
	}

	#[test]
	fn fixtures() {
		for name in FIXTURES {
			assert!(in_scope(&fixture(name)), "{name}");
		}
	}

	/// One out-of-scope SPS, or one data partition, takes the whole stream out.
	#[test]
	fn out_of_scope() {
		let stream = fixture("idr_64x64_blue_2f.h264");
		let base = sps(&stream);
		type Mutation = (&'static str, fn(&mut Sps));
		let mutations: [Mutation; 5] = [
			("interlaced", |sps| sps.frame_mbs_only_flag = false),
			("Extended profile", |sps| sps.profile_idc = 88),
			("4:2:2", |sps| {
				sps.profile_idc = 122;
				sps.chroma_format_idc = 2;
			}),
			("10-bit luma", |sps| {
				sps.profile_idc = 110;
				sps.bit_depth_luma_minus8 = 2;
			}),
			("10-bit chroma", |sps| {
				sps.profile_idc = 110;
				sps.bit_depth_chroma_minus8 = 2;
			}),
		];
		for (what, mutate) in mutations {
			let mut sps = base.clone();
			mutate(&mut sps);
			let mut out = Vec::new();
			sps.write(3, &mut out).unwrap();
			out.extend_from_slice(&stream);
			assert!(!in_scope(&out), "{what}");
		}

		// A data partition A NAL unit's header, with a byte of payload.
		let mut out = stream.clone();
		out.extend_from_slice(&[0, 0, 1, 0x62, 0x80]);
		assert!(!in_scope(&out), "data partitioning");
	}
}
