//! What GitHub, the run store and the decisions file say reaches the terminal with its control characters escaped,
//! and the JSON report as it was said (issue #585).

use std::cell::RefCell;
use std::fs;

use serde_json::{Value, json};

use super::{args, at, base, comment_json, go, pr_view, store};

const ESC: &str = "\u{1b}]8;;https://evil.example\u{7}";

#[test]
fn external_text_in_the_report_lines_is_escaped_and_the_json_keeps_it() {
    let dir = tempfile::tempdir().unwrap();
    let runs = store(dir.path());
    let decisions = dir.path().join("decisions.json");
    let note = format!("note{ESC}\r\nFAKE: line");
    let key = format!("7:gone{ESC}");
    let d = json!({ "7:r1": { "note": note, "bucket": "UNCLEAR" }, key.clone(): {} });
    fs::write(&decisions, d.to_string()).unwrap();
    let json_out = dir.path().join("out.json");
    let mut view = pr_view();
    view["headRefName"] = json!(format!("feat/x{ESC}"));
    let path = "src/a.rs\u{202e}sr.b".to_owned();
    let login = "ext\u{1b}[2J";
    let comments = json!([[comment_json(
        1,
        &format!("must-fix: {ESC}"),
        &at(&json!({ "user": { "login": login }, "path": path })),
    )]]);
    let mut argv = base(&runs);
    for (k, v) in [
        ("--reviewer", login),
        ("--decisions", decisions.to_str().unwrap()),
        ("--json", json_out.to_str().unwrap()),
    ] {
        argv.extend(args(&[k, v]));
    }
    let r = go(&argv, &comments, &view, &RefCell::default(), dir.path());
    assert_eq!(r.code, 0, "{}", r.err);
    for c in ['\u{1b}', '\u{7}', '\r', '\u{202e}'] {
        assert!(
            !r.out.contains(c),
            "{c:?} reached the terminal: {:?}",
            r.out
        );
    }
    for shown in [
        "## PR 7 feat/x\\u{1b}]8;;https://evil.example\\u{7} reviewers=ext\\u{1b}[2J ",
        "r1 [must-fix] src/a.rs\\u{202e}sr.b:41 -> UNCLEAR (note\\u{1b}]8;;https://evil.example\\u{7}\\r\\nFAKE: line)\n",
        "WARNING: decision 7:gone\\u{1b}]8;;https://evil.example\\u{7} matches no finding\n",
    ] {
        assert!(r.out.contains(shown), "{shown}\n--\n{}", r.out);
    }
    assert!(!r.out.contains("\nFAKE: line"), "{}", r.out);
    let saved: Value = serde_json::from_slice(&fs::read(json_out).unwrap()).unwrap();
    let pr = &saved["prs"]["7"];
    assert_eq!(pr["head"], json!(format!("feat/x{ESC}")));
    assert_eq!(pr["results"][0]["path"], json!(path));
    assert_eq!(pr["results"][0]["note"], json!(note));
    assert_eq!(saved["unmatchedDecisions"], json!([key]));
}

#[test]
fn a_refusal_naming_external_accounts_is_escaped_on_stderr() {
    let dir = tempfile::tempdir().unwrap();
    let comments = json!([[
        comment_json(
            1,
            "must-fix: a",
            &at(&json!({ "user": { "login": "a\u{1b}[31m" } }))
        ),
        comment_json(2, "must-fix: b", &at(&json!({ "user": { "login": "b" } }))),
    ]]);
    let r = go(
        &base(&store(dir.path())),
        &comments,
        &pr_view(),
        &RefCell::default(),
        dir.path(),
    );
    assert_eq!(r.code, 1, "{}", r.out);
    assert!(!r.err.contains('\u{1b}'), "{:?}", r.err);
    assert!(r.err.contains("a\\u{1b}[31m, b"), "{}", r.err);
}
