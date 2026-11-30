#![no_main]

use libfuzzer_sys::fuzz_target;

#[global_allocator]
static ALLOCATOR: ktmp::fuzz::Counting = ktmp::fuzz::Counting;

fuzz_target!(|data: &[u8]| {
	ktmp::fuzz::amf0(data);
});
