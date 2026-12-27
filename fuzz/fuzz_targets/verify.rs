//! Any file at all must get a verdict and never a crash.
#![no_main]
use clownpunk::replay;

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    if let Ok(r) = replay::decode(data) {
        assert_eq!(replay::encode(&r), data, "one run, one file");
    }
    let _ = replay::verify_up_to(data, 600);
});
