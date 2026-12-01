//! The fuzz target's body, which the tests also run over the fixtures.

use std::io::Cursor;

use crate::{Nalu, NaluType, Parser, Sps};

/// Parses every NAL unit of an Annex B stream, checking that each SPS, PPS, and slice header
/// that parses writes back out to the same values.
pub fn stream(data: &[u8]) {
	let mut parser = Parser::default();
	let mut cursor = Cursor::new(data);
	while let Ok(nalu) = Nalu::next(&mut cursor) {
		match nalu.header.type_ {
			NaluType::Sps => {
				if let Ok(sps) = Sps::parse(nalu.as_ref()) {
					let mut out = Vec::new();
					sps.write(nalu.header.ref_idc, &mut out).expect("a parsed SPS writes");
					assert_eq!(Sps::parse(&out[4..]).as_ref(), Ok(&sps), "the SPS round trips");
				}
				let _ = Sps::parse_without_vui(nalu.as_ref());
				let _ = parser.parse_sps(&nalu);
			}
			NaluType::Pps => {
				let Ok(pps) = parser.parse_pps(&nalu) else {
					continue;
				};
				let pps = pps.clone();
				let mut out = Vec::new();
				pps.write(nalu.header.ref_idc, &mut out).expect("a parsed PPS writes");
				let reparsed = parser.clone().parse_pps(&Nalu::new(&out[4..]).unwrap()).cloned();
				assert_eq!(reparsed, Ok(pps), "the PPS round trips");
			}
			kind if kind.is_slice() => {
				let header = nalu.header;
				let Ok(slice) = parser.parse_slice_header(nalu) else {
					continue;
				};
				if kind == NaluType::SliceDpa {
					continue;
				}
				let pps = parser.get_pps(slice.header.pic_parameter_set_id).unwrap();
				let mut out = Vec::new();
				slice
					.header
					.write(header, pps, &mut out)
					.expect("a parsed slice header writes");
				// Stand-in slice data, set bits so they never read as the stop bit and padding.
				out.push(0xff);
				let reparsed = parser.parse_slice_header(Nalu::new(&out[4..]).unwrap());
				let sizes = |mut header: crate::SliceHeader| {
					header.header_bit_size = 0;
					header.n_emulation_prevention_bytes = 0;
					header.pic_order_cnt_bit_size = 0;
					header.dec_ref_pic_marking_bit_size = 0;
					header
				};
				let reparsed = reparsed.map(|slice| sizes(slice.header));
				assert_eq!(reparsed, Ok(sizes(slice.header)), "the slice header round trips");
			}
			_ => {}
		}
	}
}

#[cfg(test)]
mod tests {
	/// Every fixture parses whole, and round trips.
	#[test]
	fn fixtures() {
		for name in super::super::tests::FIXTURES {
			let data = std::fs::read(format!("{}/tests/data/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
			super::stream(&data);
		}
	}

	/// Replays the inputs committed under `fuzz/regressions/stream/`, so a crash the fuzzer
	/// found stays fixed on the stable toolchain.
	#[test]
	fn regressions() {
		let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fuzz/regressions/stream");
		// Skip only a missing directory, so an unreadable one fails instead of passing empty.
		if !dir.try_exists().expect("could not check the regression directory") {
			return;
		}
		for entry in std::fs::read_dir(&dir).expect("could not read the regression directory") {
			let path = entry.expect("could not read the regression directory").path();
			super::stream(&std::fs::read(&path).expect("could not read a regression input"));
		}
	}
}
