//! Errors that must not turn an unreadable input into a successful review.

use std::{cell::RefCell, fs};

use serde_json::{Value, json};

use super::{USAGE, args, base, comments, go, pr_view, store};

#[test]
fn public_dispatch_preserves_parse_and_runtime_stderr_and_exit_codes() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("no-store");
    let run = crate::tools::find(crate::external::NAME).unwrap();
    for (argv, code, stderr) in [
        (
            args(&["--bogus"]),
            2,
            format!("Unknown option '--bogus'\n{USAGE}\n"),
        ),
        (
            base(missing.to_str().unwrap()),
            1,
            format!("no run store at {}\n", missing.display()),
        ),
    ] {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        assert_eq!(run(dir.path(), &argv, &mut out, &mut err).unwrap(), code);
        assert!(out.is_empty());
        assert_eq!(String::from_utf8(err).unwrap(), stderr);
    }
}

#[test]
fn decisions_errors_name_the_file_and_distinguish_syntax_from_shape() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("decisions.json");
    let mut argv = base(&store(dir.path()));
    argv.extend(args(&["--decisions", file.to_str().unwrap()]));
    let calls = RefCell::default();
    for (input, why) in [
        ("{}!", "unexpected text after the value at position 2"),
        ("[]", "not an object of \"<pr>:<id>\" decisions"),
        (r#"{"7:x":null}"#, "7:x: not a decision"),
        (r#"{"7:x":{"matches":{}}}"#, "7:x: matches is not an array"),
    ] {
        fs::write(&file, input).unwrap();
        let r = go(&argv, &comments(), &pr_view(), &calls, dir.path());
        assert_eq!(r.code, 1, "{input}: {}", r.out);
        assert_eq!(r.err, format!("{}: {why}\n", file.display()));
        assert!(calls.borrow().is_empty());
    }
}

fn invalid_cache(kind: &str, input: &str, why: &str) {
    let dir = tempfile::tempdir().unwrap();
    let mut argv = base(&store(dir.path()));
    argv.extend(args(&["--cache-dir", dir.path().to_str().unwrap()]));
    fs::write(dir.path().join("example_repo-7.comments.json"), "[]").unwrap();
    fs::write(dir.path().join("example_repo-7.pr.json"), "{}").unwrap();
    let file = dir.path().join(format!("example_repo-7.{kind}.json"));
    fs::write(&file, input).unwrap();
    let calls = RefCell::default();
    let r = go(&argv, &Value::Null, &Value::Null, &calls, dir.path());
    assert_eq!(r.code, 1, "{}", r.out);
    assert_eq!(r.err, format!("{}: {why}\n", file.display()));
    assert!(!r.out.contains("## PR"));
    assert!(calls.borrow().is_empty());
}

#[test]
fn cached_comments_must_be_a_flat_list_of_objects() {
    invalid_cache("comments", "{}", "expected an array of comments");
    for bad in ["[[{}]]", "[{},[]]", "[{},null]"] {
        invalid_cache("comments", bad, "expected a comment object");
    }
}

#[test]
fn cached_pr_must_be_an_object() {
    invalid_cache("pr", "[]", "expected a PR object");
}

#[test]
fn wrong_live_answer_is_not_cached() {
    for (pages, view, kind, why) in [
        (
            json!({}),
            pr_view(),
            "comments",
            "gh api: expected an array of comment pages",
        ),
        (
            json!([{}]),
            pr_view(),
            "comments",
            "gh api: expected an array of comment pages",
        ),
        (
            json!([[{}], {}]),
            pr_view(),
            "comments",
            "gh api: expected an array of comment pages",
        ),
        (
            json!([[{}], [{}, null]]),
            pr_view(),
            "comments",
            "gh api: expected a comment object",
        ),
        (
            json!([[]]),
            json!(null),
            "pr",
            "gh pr view: expected a PR object",
        ),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let mut argv = base(&store(dir.path()));
        argv.extend(args(&["--cache-dir", dir.path().to_str().unwrap()]));
        let r = go(&argv, &pages, &view, &RefCell::default(), dir.path());
        assert_eq!(r.code, 1, "{}", r.out);
        assert_eq!(r.err, format!("{why}\n"));
        assert!(!r.out.contains("## PR"));
        assert!(
            !dir.path()
                .join(format!("example_repo-7.{kind}.json"))
                .exists()
        );
    }
}
