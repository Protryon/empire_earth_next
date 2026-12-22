#![no_main]

libfuzzer_sys::fuzz_target!(|data: &[u8]| ee_fuzz::run("ai_blocks", data));
