use std::{cell::RefCell, fs};

use serde_json::{Value, json};

use super::{args, at, base, comment_json, comments, go, pr_view, store};

#[test]
fn without_decisions_json_lists_ranked_candidates_but_no_matches() {
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("report.json");
    let mut argv = base(&store(dir.path()));
    argv.extend(args(&["--json", output.to_str().unwrap()]));
    // The inline location finds the first ledger row; the cited location finds the better match.
    let finding = comment_json(1, "must-fix: unrelated `src/z.rs:9`", &at(&json!({})));
    let r = go(
        &argv,
        &json!([[finding]]),
        &pr_view(),
        &RefCell::default(),
        dir.path(),
    );
    assert_eq!(r.code, 0, "{}", r.err);
    let saved: Value = serde_json::from_slice(&fs::read(output).unwrap()).unwrap();
    let pr = &saved["prs"]["7"];
    let result = &pr["results"][0];
    assert_eq!(pr.get("craftOnly"), Some(&Value::Null));
    assert_eq!(result.get("bucket"), Some(&Value::Null));
    assert_eq!(result.get("note"), Some(&Value::Null));
    assert_eq!(result["matches"], json!([]));
    assert_eq!(result["nCands"], 2);
    assert_eq!(
        result["cands"],
        json!([
            {
                "fp": "fp000002", "file": "src/z.rs", "line": 9, "sev": "Medium",
                "tier": "confirmed", "disp": "open", "title": "unrelated", "score": 0.5,
                "rec": "2026-10-01T00-00-00Z", "head": "22222222", "before": true
            },
            {
                "fp": "fp000001", "file": "src/a.rs", "line": 40, "sev": "High",
                "tier": "confirmed", "disp": "open", "title": "lock guard dropped before write", "score": 0,
                "rec": "2026-10-01T00-00-00Z", "head": "22222222", "before": true
            }
        ])
    );
}

#[test]
fn writing_json_to_a_directory_exits_1_and_names_the_destination() {
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("report.json");
    fs::create_dir(&output).unwrap();
    let mut argv = base(&store(dir.path()));
    argv.extend(args(&["--json", output.to_str().unwrap()]));
    let r = go(
        &argv,
        &comments(),
        &pr_view(),
        &RefCell::default(),
        dir.path(),
    );
    assert_eq!(r.code, 1, "{}", r.err);
    let prefix = format!("match-external-findings: {}: ", output.display());
    assert!(
        r.err
            .strip_prefix(&prefix)
            .is_some_and(|why| !why.trim().is_empty()),
        "{}",
        r.err
    );
}
