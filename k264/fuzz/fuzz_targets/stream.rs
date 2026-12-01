#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| k264::fuzz::stream(data));
