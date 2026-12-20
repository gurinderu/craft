#![no_main]

use craft_review::rubric_inline::{defang_fences, inlined_skills, strip_inlined_blocks};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(untrusted) = std::str::from_utf8(data) {
        let defanged = defang_fences(untrusted);
        assert!(inlined_skills(&defanged).is_empty());

        let prompt = format!("Trusted header\nCHANGE CONTEXT:\n{untrusted}");
        assert!(inlined_skills(&prompt).is_empty());

        let tail = format!("SLICE:\n{untrusted}");
        let with_trusted = format!(
            "=== INLINED RUBRIC: review-rules ===\nbody\n=== END INLINED RUBRIC: review-rules ===\n{tail}"
        );
        assert_eq!(inlined_skills(&with_trusted), vec!["review-rules"]);
        assert!(strip_inlined_blocks(&with_trusted).ends_with(&tail));
    }
});
