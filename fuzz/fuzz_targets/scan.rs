#![no_main]
use libfuzzer_sys::fuzz_target;
fuzz_target!(|bytes: &[u8]| {
    let result = anton_engine::inspect(bytes).unwrap();
    assert!(result.bytes_inspected <= bytes.len() as u64);
});
