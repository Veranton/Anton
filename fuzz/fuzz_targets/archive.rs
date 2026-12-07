#![no_main]
use libfuzzer_sys::fuzz_target;
fuzz_target!(|bytes: &[u8]| {
    if bytes.len() <= anton_engine::archive::ARCHIVE_LIMIT {
        let _ = anton_engine::archive::inspect_zip(bytes);
    }
});
