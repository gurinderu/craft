//! Errors that must not turn an unreadable input into a successful review.

use std::{cell::RefCell, fs};

use serde_json::json;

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
        (r#"{"7:x":"same guard"}"#, "7:x: not a decision"),
        (r#"{"7:x":[]}"#, "7:x: not a decision"),
        (r#"{"7:x":0}"#, "7:x: not a decision"),
        (r#"{"7:x":{"matches":""}}"#, "7:x: matches is not an array"),
        (
            r#"{"7:x":{"matches":["fp000001"]}}"#,
            "7:x: matches[0] is not an object",
        ),
    ] {
        fs::write(&file, input).unwrap();
        let r = go(&argv, &comments(), &pr_view(), &calls, dir.path());
        assert_eq!(r.code, 1, "{input}: {}", r.out);
        assert_eq!(r.err, format!("{}: {why}\n", file.display()));
        assert!(calls.borrow().is_empty());
    }
}

#[test]
fn an_explicit_bucket_is_one_of_the_buckets_and_a_null_one_is_none() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("decisions.json");
    let mut argv = base(&store(dir.path()));
    argv.extend(args(&["--decisions", file.to_str().unwrap()]));
    let all = crate::external::matching::BUCKETS.join(", ");
    for (bucket, shown) in [("\"\"", "\"\""), ("false", "false"), ("0", "0")] {
        fs::write(&file, format!(r#"{{"7:x":{{"bucket":{bucket}}}}}"#)).unwrap();
        let r = go(
            &argv,
            &comments(),
            &pr_view(),
            &RefCell::default(),
            dir.path(),
        );
        assert_eq!(r.code, 1, "{bucket}: {}", r.out);
        assert_eq!(
            r.err,
            format!(
                "{}: 7:x: bucket {shown} is not one of {all}\n",
                file.display()
            )
        );
        assert!(!r.out.contains("## PR"), "{}", r.out);
    }
    fs::write(&file, r#"{"7:x":{"bucket":null,"matches":null}}"#).unwrap();
    let r = go(
        &argv,
        &comments(),
        &pr_view(),
        &RefCell::default(),
        dir.path(),
    );
    assert_eq!(r.code, 0, "{}", r.err);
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
