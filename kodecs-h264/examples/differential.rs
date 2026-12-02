//! Prints the differential target's verdict on each file named, for triaging what it finds.
//! `-v` first lists each NAL unit and what the new parser made of it.

#[path = "../tests/common/mod.rs"]
mod common;

use std::process::ExitCode;

fn main() -> ExitCode {
	let mut result = ExitCode::SUCCESS;
	let mut verbose = false;
	for arg in std::env::args().skip(1) {
		if arg == "-v" {
			verbose = true;
			continue;
		}
		let data = std::fs::read(&arg).expect("readable input");
		if verbose {
			let mut parser = kodecs_h264::syntax::Parser::new(data.len());
			let mut remaining = data.as_slice();
			while !remaining.is_empty() {
				let before = remaining.len();
				let unit = parser.next(&mut remaining);
				if matches!(unit, Ok(None)) {
					break;
				}
				let mut detail = format!("{unit:?}");
				detail.truncate(200);
				println!("{} bytes: {detail}", before - remaining.len());
			}
		}
		match common::compare(&data) {
			Ok(()) => println!("{arg}: agree"),
			Err(mismatch) => {
				eprintln!("{arg}: {mismatch}");
				result = ExitCode::FAILURE;
			}
		}
	}
	result
}
