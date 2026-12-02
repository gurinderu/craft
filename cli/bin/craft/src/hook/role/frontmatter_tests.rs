use super::is_reviewer;

#[test]
fn a_reviewer_is_named_or_led_by_review_and_says_no_fix_apply_or_address_word() {
    for (name, description) in [
        ("reviewer", ""),
        ("review-bot", ""),
        (
            "code-checker",
            "Cold review of a finished batch — reads the diff.",
        ),
        ("rv", "Reviews code."),
        ("prefix-reviewer", "Reads the diff and reports defects."),
    ] {
        assert!(is_reviewer(name, description), "{name}: {description}");
    }
    for (name, description) in [
        ("review-fixer", ""),
        ("fix-review-findings", ""),
        ("review_fixer", ""),
        ("Address-Review", ""),
        ("review-applier", ""),
        ("helper", "Applies review findings to the code."),
        ("helper", "Fixes what a review finds."),
        (
            "code-checker",
            "Review findings addressed — one file group.",
        ),
        ("designer", "Bulky judgment work — not for review."),
        (
            "verifier",
            "Cold acceptance of a claim — not for reviewing design.",
        ),
    ] {
        assert!(!is_reviewer(name, description), "{name}: {description}");
    }
}
