mod common;

#[test]
fn fixtures() {
	let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data");
	compare_inputs(&dir);
}

fn compare_inputs(dir: &std::path::Path) {
	for entry in std::fs::read_dir(dir).unwrap() {
		let path = entry.unwrap().path();
		common::compare(&std::fs::read(&path).unwrap())
			.unwrap_or_else(|mismatch| panic!("{}: {mismatch}", path.display()));
	}
}

/// A length-prefixed sample can keep padding that the Annex B delimiter would consume.
#[test]
fn transport_padding() {
	use kodecs_h264::syntax::{Error, Nalu, Parser, Sps, Unit};

	let stream = include_bytes!("data/seq_64x64_pattern_5f.h264");
	let mut remaining = stream.as_slice();
	let mut parser = Parser::new();
	while let Some(nal) = Nalu::next(&mut remaining).unwrap() {
		if nal.header.unit_type == 7 {
			let mut padded = vec![(nal.header.ref_idc << 5) | 7];
			padded.extend_from_slice(nal.payload);
			let plain = Sps::parse(&padded).unwrap();
			padded.extend_from_slice(&[0; 8]);
			assert_eq!(Sps::parse(&padded), Ok(plain.clone()));
			assert_eq!(parser.parse(&padded), Ok(Unit::Sps(plain.id)));
			assert_eq!(parser.sps(plain.id), Some(&plain));
			assert_eq!(parser.parse(&[0; 8]), Err(Error::Range));
			return;
		}
	}
	panic!("fixture must contain an SPS");
}

/// Recovery-point SEI payloads have an explicit byte length and can end at their last bit.
#[test]
fn sei_payload_boundary() {
	use kodecs_h264::syntax::{BitReader, Error};

	let mut reader = BitReader::new(&[0b0010_0000]).unwrap();
	assert_eq!(reader.read_ue(), Ok(3));
	assert_eq!(reader.skip_bits(4), Err(Error::Eof));
	assert_eq!(reader.read_bits(3), Ok(0));
	assert_eq!(reader.read_bit(), Err(Error::Eof));
}

#[test]
fn regressions() {
	let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fuzz/regressions/differential");
	if dir.try_exists().unwrap() {
		compare_inputs(&dir);
	}
}
