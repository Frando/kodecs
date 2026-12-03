#![no_main]

#[path = "../../tests/common/mod.rs"]
mod common;

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    if let Err(mismatch) = common::compare(data) {
        panic!("{mismatch}");
    }
});
