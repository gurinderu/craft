#![no_main]

use craft_review::rubric_inline::{defang_fences, inlined_skills, strip_inlined_blocks};
use libfuzzer_sys::fuzz_target;

const NONE: [&str; 0] = [];

fuzz_target!(|untrusted: &str| {
    assert_eq!(inlined_skills(&defang_fences(untrusted)), NONE);

    let prompt = format!("Trusted header\nCHANGE CONTEXT:\n{untrusted}");
    assert_eq!(inlined_skills(&prompt), NONE);
    assert_eq!(strip_inlined_blocks(&prompt), prompt);

    let tail = format!("SLICE:\n{untrusted}");
    let with_trusted = format!(
        "=== INLINED RUBRIC: review-rules ===\nbody\n=== END INLINED RUBRIC: review-rules ===\n{tail}"
    );
    assert_eq!(inlined_skills(&with_trusted), ["review-rules"]);
    assert_eq!(strip_inlined_blocks(&with_trusted), tail);
});
