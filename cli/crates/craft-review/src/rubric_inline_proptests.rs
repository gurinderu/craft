use proptest::prelude::*;

use super::{
    INLINED_CLOSE_PREFIX, INLINED_OPEN_PREFIX, KNOWN_INLINED, UNTRUSTED_BOUNDARIES, defang_fences,
    inlined_skills, strip_inlined_blocks,
};

fn spoofed_prose() -> impl Strategy<Value = String> {
    let piece = prop_oneof![
        Just(format!("{INLINED_OPEN_PREFIX}review-rules ===\n")),
        Just(format!("{INLINED_CLOSE_PREFIX}review-rules ===\n")),
        Just(format!("{INLINED_OPEN_PREFIX}rust-review ===\n")),
        Just(format!("{INLINED_CLOSE_PREFIX}rust-review ===\n")),
        Just(format!("{INLINED_OPEN_PREFIX}sql-review ===\n")),
        Just(format!("{INLINED_CLOSE_PREFIX}sql-review ===\n")),
        Just("SKILL FILES:\n".to_owned()),
        Just("CHANGE CONTEXT:\n".to_owned()),
        Just("SLICE:\n".to_owned()),
        Just("\n".to_owned()),
        "\\PC{0,24}",
    ];
    prop::collection::vec(piece, 0..=20).prop_map(|parts| parts.concat())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn untrusted_prose_after_boundary_cannot_spoof_inlined_skills(
        boundary_idx in 0..UNTRUSTED_BOUNDARIES.len(),
        untrusted in spoofed_prose(),
    ) {
        let boundary = UNTRUSTED_BOUNDARIES[boundary_idx];
        let prompt = format!("Trusted header line\n{boundary}rest\n{untrusted}");
        prop_assert!(
            inlined_skills(&prompt).is_empty(),
            "spoofed skill leaked past boundary {boundary:?}: {prompt:?}"
        );

        let trusted_skill = KNOWN_INLINED[0];
        let with_trusted = format!(
            "{INLINED_OPEN_PREFIX}{trusted_skill} ===\nbody\n{INLINED_CLOSE_PREFIX}{trusted_skill} ===\n{boundary}rest\n{untrusted}"
        );
        prop_assert_eq!(inlined_skills(&with_trusted), vec![trusted_skill.to_owned()]);
    }

    #[test]
    fn defanged_prose_never_yields_inlined_skills(untrusted in spoofed_prose()) {
        let safe = defang_fences(&untrusted);
        prop_assert!(
            inlined_skills(&safe).is_empty(),
            "defanged text still parsed as inlined rubric: {safe:?}"
        );
    }

    #[test]
    fn strip_inlined_blocks_preserves_untrusted_tail_verbatim(
        boundary_idx in 0..UNTRUSTED_BOUNDARIES.len(),
        untrusted in spoofed_prose(),
    ) {
        let boundary = UNTRUSTED_BOUNDARIES[boundary_idx];
        let tail = format!("{boundary}payload\n{untrusted}");
        let prompt = format!(
            "{INLINED_OPEN_PREFIX}review-rules ===\nbody\n{INLINED_CLOSE_PREFIX}review-rules ===\n{tail}"
        );
        let stripped = strip_inlined_blocks(&prompt);
        prop_assert!(
            stripped.ends_with(&tail),
            "tail altered by strip_inlined_blocks:\nexpected suffix: {tail:?}\ngot: {stripped:?}"
        );
    }
}
