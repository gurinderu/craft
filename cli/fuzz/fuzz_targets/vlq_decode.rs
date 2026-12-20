#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        let _ = craft_engine_map::vlq::decode_vlq(text);
        let _ = craft_engine_map::vlq::decode_mappings(text);
    }
});
