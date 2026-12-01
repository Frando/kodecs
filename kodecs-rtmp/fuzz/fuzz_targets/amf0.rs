#![no_main]

use libfuzzer_sys::fuzz_target;

#[global_allocator]
static ALLOCATOR: kodecs_rtmp::fuzz::Counting = kodecs_rtmp::fuzz::Counting;

fuzz_target!(|data: &[u8]| {
	kodecs_rtmp::fuzz::amf0(data);
});
