#![no_main]

libfuzzer_sys::fuzz_target!(|data: &[u8]| ee_fuzz::run("run_host_messages", data));
