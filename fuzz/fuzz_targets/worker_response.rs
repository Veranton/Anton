#![no_main]
use libfuzzer_sys::fuzz_target;
fuzz_target!(|bytes: &[u8]| { let _ = anton_engine::decode_diagnostic_response(bytes); });
