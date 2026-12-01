//! Whose findings are measured: without `--reviewer` never the PR author and never a guess between candidates
//! (issue #586); with it, each named reviewer read in its own format (issue #592).

use std::cell::RefCell;

use serde_json::{Value, json};

use super::{Ran, args, at, base, comment_json, go, pr_view, store};

const MARK: &str = "<!-- review:request-0a1b2c:1 -->";

fn by(id: u64, login: &str, body: &str) -> Value {
    comment_json(id, body, &at(&json!({ "user": { "login": login } })))
}

fn run(comments: &[Value], reviewer: Option<&str>) -> Ran {
    let dir = tempfile::tempdir().unwrap();
    let mut argv = base(&store(dir.path()));
    if let Some(r) = reviewer {
        argv.extend(args(&["--reviewer", r]));
    }
    go(
        &argv,
        &json!([comments]),
        &pr_view(),
        &RefCell::default(),
        dir.path(),
    )
}

#[test]
fn one_marking_account_besides_the_pr_author_is_the_reviewer_and_is_named() {
    let r = run(
        &[
            by(
                1,
                "fluence-bot",
                &format!("Important: lock dropped\n\n{MARK}"),
            ),
            by(2, "pr-author", &format!("Nit: my own\n\n{MARK}")),
            by(3, "second-reviewer", "must-fix: a human's note"),
        ],
        None,
    );
    assert_eq!(r.code, 0, "{}", r.err);
    assert!(
        r.out.contains("\nreviewer: fluence-bot (fluence-review marks), format fluence-review: 1 finding(s) parsed, 1 with a severity\n"),
        "{}",
        r.out
    );
}

#[test]
fn more_than_one_candidate_is_refused_naming_them() {
    for (comments, why) in [
        (
            vec![
                by(1, "fluence-bot", &format!("Important: a\n\n{MARK}")),
                by(2, "other-bot", &format!("Nit: b\n\n{MARK}")),
            ],
            "fluence-review marks posted by more than one account: fluence-bot, other-bot; pass --reviewer <login>",
        ),
        (
            vec![
                by(1, "ext-reviewer", "must-fix: a"),
                by(2, "second-reviewer", "should-fix: b"),
                by(3, "pr-author", "thanks"),
            ],
            "more than one account commented: ext-reviewer, second-reviewer; pass --reviewer <login>",
        ),
    ] {
        let r = run(&comments, None);
        assert_eq!(r.code, 1, "{}", r.out);
        assert_eq!(r.err, format!("PR 7: no reviewer chosen — {why}\n"));
        assert!(!r.out.contains("## PR"), "{}", r.out);
        let named = run(&comments, Some(comments_login(&comments)));
        assert_eq!(named.code, 0, "{}", named.err);
    }
}

fn comments_login(comments: &[Value]) -> &str {
    comments[0]["user"]["login"].as_str().unwrap()
}

#[test]
fn each_named_reviewer_is_read_in_its_own_format() {
    let r = run(
        &[
            by(
                1,
                "fluence-bot",
                &format!("Important: lock dropped\n\n{MARK}"),
            ),
            by(2, "fluence-bot", "an unmarked aside"),
            by(3, "ext-reviewer", "must-fix: the guard is gone"),
            by(
                4,
                "ext-reviewer",
                "Important: no severity in a generic post",
            ),
        ],
        Some("ext-reviewer,fluence-bot"),
    );
    assert_eq!(r.code, 0, "{}", r.err);
    for line in [
        " reviewers=ext-reviewer,fluence-bot findings=3 ",
        "\nr1 [important(should-fix)] src/a.rs:41 ",
        "\nr3 [must-fix] src/a.rs:41 ",
        "\nr4 [-] src/a.rs:41 ",
    ] {
        assert!(r.out.contains(line), "{line}\n--\n{}", r.out);
    }
    assert!(!r.out.contains("\nr2 "), "{}", r.out);
}

#[test]
fn a_mixed_set_of_named_reviewers_says_which_format_each_was_read_in() {
    let r = run(
        &[
            by(1, "fluence-bot", &format!("Pre-existing: base\n\n{MARK}")),
            by(3, "ext-reviewer", "must-fix: the guard is gone"),
        ],
        Some("ext-reviewer,fluence-bot"),
    );
    assert!(
        r.out.contains("(--reviewer), format fluence-review for fluence-bot, generic for the rest: 1 finding(s) parsed, 1 with a severity, 1 pre-existing set aside\n"),
        "{}",
        r.out
    );
}

#[test]
fn a_named_reviewer_with_no_finding_is_never_silent() {
    let r = run(&[by(1, "ext-reviewer", "must-fix: a")], Some("nobody"));
    assert_eq!(r.code, 0, "{}", r.err);
    assert!(
        r.out.contains("\nWARNING: reviewer: nobody (--reviewer), format generic: 0 finding(s) parsed, 0 with a severity\n"),
        "{}",
        r.out
    );
}
