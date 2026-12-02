//! Prints the differential target's verdict on each file named, for triaging what it finds.
//! `-v` first lists each NAL unit and what the new parser made of it.

#[path = "../tests/common/mod.rs"]
mod common;

use std::io::Cursor;

fn main() {
	let mut verbose = false;
	for arg in std::env::args().skip(1) {
		if arg == "-v" {
			verbose = true;
			continue;
		}
		let data = std::fs::read(&arg).expect("readable input");
		if verbose {
			let mut parser = kodecs_h264::syntax::Parser::new(data.len());
			let mut cursor = Cursor::new(&data[..]);
			loop {
				// As in `fuzz::compare`: skip an empty NAL unit, stop at the stream's end.
				let nalu = match kodecs_h264::Nalu::next(&mut cursor) {
					Ok(nalu) => nalu,
					Err(kodecs_h264::Error::NoStartCode) => break,
					Err(_) => continue,
				};
				let bytes = nalu.as_ref();
				let mut unit = format!("{:?}", parser.parse(bytes));
				unit.truncate(200);
				println!(
					"{:?} {} bytes {:02x?}: {unit}",
					nalu.header.type_,
					bytes.len(),
					&bytes[..bytes.len().min(12)]
				);
			}
		}
		match common::compare(&data) {
			Ok(()) => println!("{arg}: agree"),
			Err(mismatch) => panic!("{arg}: {mismatch}"),
		}
	}
}
