//! Any inputs at all must play through, and play the same twice.
#![no_main]
use clownpunk::replay::{self, Verdict};

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    let file = replay::file_from_any_bytes(data);
    let first = replay::verify_up_to(&file, 1200);
    assert!(!matches!(first, Verdict::Unsupported), "it is well-formed");
    assert_eq!(first, replay::verify_up_to(&file, 1200));
});
