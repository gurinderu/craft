use crate::git::Diff;
use crate::git::across::Across;

fn diff(across: Option<Across>) -> Diff {
    Diff {
        base: "abc".into(),
        merge_base: "abc".into(),
        head: "def".into(),
        dirty: false,
        worktree: String::new(),
        files: Vec::new(),
        stat: String::new(),
        log: String::new(),
        across,
    }
}

fn merged(synthetic: &str) -> Across {
    Across {
        merge: "m".repeat(40),
        parent: "p".repeat(40),
        synthetic: synthetic.into(),
        ..Across::default()
    }
}

#[test]
fn an_empty_delta_after_a_clean_merge_ends_with_nothing_to_review_held_at_warning() {
    let got = crate::coverage::exit(&diff(Some(merged(&"s".repeat(40)))), 0, "Rust", true).unwrap();
    assert_eq!(got.verdict, crate::coverage::NOTHING_TO_REVIEW_HELD);
    let p = "p".repeat(40);
    assert_eq!(
        got.line,
        format!(
            "⚠️ Warning (NOTHING TO REVIEW) — nothing of the branch's own changed since `abc`: only the merge `mmmmmmmmmmmm` of `{p}`, which the synthetic base takes out. No lens ran because none had anything to look at; not an approval."
        )
    );
    assert!(!got.line.contains("check the base"), "{}", got.line);
    assert_eq!(got.not_run, None);
}

#[test]
fn an_empty_diff_read_otherwise_stays_incomplete() {
    for across in [None, Some(merged(""))] {
        let got = crate::coverage::exit(&diff(across), 0, "Rust", true).unwrap();
        assert_eq!(got.verdict, "INCOMPLETE (empty diff)");
    }
}
