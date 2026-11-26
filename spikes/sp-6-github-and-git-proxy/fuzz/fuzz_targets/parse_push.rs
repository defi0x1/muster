#![no_main]
//! Raw worker bytes into the ref-command parser and the advertisement rewrite.
//! Run: cargo +nightly fuzz run parse_push -- -max_total_time=60
use libfuzzer_sys::fuzz_target;
use sp6_git_proxy::pkt;

fuzz_target!(|data: &[u8]| {
    if let Ok(req) = pkt::parse_push(data) {
        assert!(req.pack_offset <= data.len());
        // Build a refusal from whatever parsed; must not panic either.
        let reasons = vec![Some("x".to_string()); req.commands.len()];
        let _ = pkt::rejection(&req.caps, &req.commands, &reasons, "x");
    }
    let _ = pkt::add_capability(data, "no-thin");
});
