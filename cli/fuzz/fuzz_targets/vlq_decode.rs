#![no_main]

use craft_engine_map::vlq::{decode_mappings, decode_vlq};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|text: &str| {
    // A segment's fields are read one after another: a text that decodes, written twice, says the
    // same numbers twice.
    if let Ok(numbers) = decode_vlq(text) {
        let twice = decode_vlq(&format!("{text}{text}"));
        assert_eq!(twice.ok(), Some([numbers.clone(), numbers].concat()));
    }
    if let Ok(lines) = decode_mappings(text) {
        assert_eq!(lines.len(), text.split(';').count());
        for (line, written) in lines.iter().zip(text.split(';')) {
            let segments = written.split(',').filter(|s| !s.is_empty());
            assert_eq!(line.len(), segments.count());
        }
    }
});
