use super::{Brief, brief_of};

#[test]
fn a_brief_is_read_by_its_pasted_line_then_by_the_review_class_else_not_known() {
    for (brief, want) in [
        (
            "Fix only: patch this file group of the triage plan",
            Brief::Fix,
        ),
        (
            "Review only: report findings only, change no code",
            Brief::Review,
        ),
        ("Fix only: x. Review only: y.", Brief::Either),
        ("review the parser", Brief::Review),
        ("review PR #3", Brief::Review),
        // The findings class holds a reviewer's brief as well as a fixer's: not known.
        (
            "review the diff and report findings with their severity",
            Brief::Either,
        ),
        ("fix the review findings in parser.rs", Brief::Either),
        ("look at the parser", Brief::Either),
        (
            "\u{43F}\u{43E}\u{441}\u{43C}\u{43E}\u{442}\u{440}\u{438} PR",
            Brief::Either,
        ),
    ] {
        assert_eq!(brief_of(brief), want, "{brief}");
    }
}
