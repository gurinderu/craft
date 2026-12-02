use super::{Brief, brief_of};

#[test]
fn a_brief_is_read_by_its_pasted_line_alone_else_not_known() {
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
        // A brief of the review class may be a fixer's: only the pasted line picks one.
        ("review the parser", Brief::Either),
        ("review PR #3", Brief::Either),
        (
            "Fix the null check in parser.rs that PR #42 asks for, then run the tests",
            Brief::Either,
        ),
        (
            "Apply the rename the review of PR #42 suggested in parser.rs",
            Brief::Either,
        ),
        (
            "fix what https://github.com/o/r/pull/42 asks for",
            Brief::Either,
        ),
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
