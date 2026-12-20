#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        let once = craft_store::plain::line(text);
        assert!(once.chars().all(|c| !c.is_control()));
        let twice = craft_store::plain::line(&once);
        assert_eq!(twice, once);
    }
});
