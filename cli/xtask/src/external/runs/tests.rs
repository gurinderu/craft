use craft_store::js::Obj;
use serde_json::{Value, json};

use super::{Run, branch_runs, in_pathspec, projects_of, remote_repos, reviewed};
use crate::external::fixtures::{merged, obj, sha};
use crate::external::github::PrView;

mod fork;
mod remotes;

fn view() -> PrView {
    PrView {
        head_ref: "feat/x".into(),
        commits: (1..=4).map(sha).collect(),
        ..PrView::default()
    }
}

/// A review run on the PR's branch at commit `head` (an index into its commits), as `over` changes it.
fn rec(ts: &str, head: u32, over: &Value) -> Obj {
    let base = json!({ "name": "review", "ts": ts, "project": "/work/repo", "branch": "feat/x", "head": sha(head + 1), "ledger": [] });
    obj(&merged(base, over))
}

fn runs(records: &[Obj]) -> Vec<Run> {
    branch_runs(records, &view(), &["/work/repo".to_owned()], true)
}

#[test]
fn a_git_remote_listing_names_its_github_repositories_whatever_the_url_form() {
    let v = "origin\thttps://github.com/Example/Repo.git (fetch)\nup\tgit@github.com:example/other (push)\nx\tssh://git@github.com/example/third.git (fetch)\ny\thttps://gitlab.com/example/repo (fetch)\nz\thttps://github.com/example/last";
    let got: Vec<String> = remote_repos(v).into_iter().collect();
    assert_eq!(
        got,
        [
            "example/last",
            "example/other",
            "example/repo",
            "example/third"
        ]
    );
}

#[test]
fn the_projects_of_a_repository_are_the_recorded_checkouts_whose_remotes_name_it() {
    let records = [
        rec("t", 0, &json!({})),
        rec("t", 0, &json!({ "project": "/work/fork" })),
        rec("t", 0, &json!({ "project": "/gone" })),
    ];
    let remotes = |d: &str| match d {
        "/work/repo" => "origin\thttps://github.com/example/repo (fetch)\n".to_owned(),
        "/work/fork" => "origin\thttps://github.com/someone/repo (fetch)\n".to_owned(),
        _ => String::new(),
    };
    let remotes = |d: &str| Ok(remotes(d));
    assert_eq!(
        projects_of(&records, "Example/Repo", &remotes),
        (vec!["/work/repo".to_owned()], Vec::new())
    );
}

#[test]
fn the_prs_runs_are_review_runs_of_its_projects_on_its_branch_or_at_its_commits_oldest_first() {
    let got = runs(&[
        rec("2026-10-03T00-00-00Z", 3, &json!({})),
        rec(
            "2026-10-01T00-00-00Z",
            0,
            &json!({ "branch": "other", "name": "cli-review" }),
        ),
        rec(
            "2026-10-02T00-00-00Z",
            9,
            &json!({ "head": "f".repeat(40) }),
        ),
        rec(
            "2026-10-02T00-00-00Z",
            1,
            &json!({ "name": "adversarial-review" }),
        ),
        rec(
            "2026-10-02T00-00-00Z",
            1,
            &json!({ "branch": "other", "head": "e".repeat(40) }),
        ),
        rec(
            "2026-10-02T00-00-00Z",
            1,
            &json!({ "project": "/work/other-repo" }),
        ),
        rec("2026-10-02T00-00-00Z", 1, &json!({ "ts": 5 })),
    ]);
    let read: Vec<(&str, i64)> = got.iter().map(|r| (r.ts.as_str(), r.h_idx)).collect();
    assert_eq!(
        read,
        [
            ("2026-10-01T00-00-00Z", 0),
            ("2026-10-02T00-00-00Z", -1),
            ("2026-10-03T00-00-00Z", 3)
        ]
    );
}

#[test]
fn runs_keep_equal_instants_in_input_order_and_unparseable_times_last() {
    let first = "2026-10-01T00:00:00Z";
    let same = "2026-10-01T00-00-00Z";
    let later = "2026-10-02T00-00-00Z";
    let got = runs(&[later, "unknown", first, "missing", same].map(|ts| rec(ts, 0, &json!({}))));

    let times: Vec<_> = got.iter().map(|r| r.ts.as_str()).collect();
    assert_eq!(times, [first, same, later, "unknown", "missing"]);
    assert!(got[3..].iter().all(|r| r.at.is_nan()));
}

#[test]
fn a_run_is_dead_when_partial_incomplete_or_with_anything_not_run_and_its_scope_is_its_path() {
    let got = runs(&[
        rec("2026-10-01T00-00-00Z", 0, &json!({ "partial": true })),
        rec(
            "2026-10-02T00-00-00Z",
            0,
            &json!({ "verdict": "INCOMPLETE" }),
        ),
        rec("2026-10-03T00-00-00Z", 0, &json!({ "notRun": ["x"] })),
        rec(
            "2026-10-04T00-00-00Z",
            0,
            &json!({ "verdict": "Warning (PARTIAL COVERAGE)", "notRun": [], "path": "src/a/", "lensScope": "full" }),
        ),
        rec(
            "2026-10-05T00-00-00Z",
            0,
            &json!({ "lensScope": "delta", "path": "." }),
        ),
        rec("2026-10-06T00-00-00Z", 0, &json!({ "partial": "yes" })),
    ]);
    let read: Vec<(bool, bool, &str)> = got
        .iter()
        .map(|r| (r.dead, r.delta, r.scope.as_str()))
        .collect();
    assert_eq!(
        read,
        [
            (true, false, ""),
            (true, false, ""),
            (true, false, ""),
            (false, false, "src/a"),
            (false, true, ""),
            (false, false, "")
        ]
    );
}

#[test]
fn a_ledger_row_has_every_field_and_a_line_only_when_it_is_a_number() {
    let ledger = json!({ "ledger": [{ "fp": "a", "line": "3", "title": 7 }, null, "x", { "fp": "b", "line": 4 }] });
    let got = runs(&[rec("2026-10-01T00-00-00Z", 0, &ledger)]);
    let read: Vec<(&str, Option<f64>, &str)> = got[0]
        .ledger
        .iter()
        .map(|l| (l.fp.as_str(), l.line, l.title.as_str()))
        .collect();
    assert_eq!(read, [("a", None, ""), ("b", Some(4.0), "")]);
}

#[test]
fn a_run_reviewed_a_file_inside_its_scope_and_not_among_its_uncovered_files() {
    let run = |scope: &str, uncovered: &[&str]| {
        let mut r = runs(&[rec(
            "2026-10-01T00-00-00Z",
            0,
            &json!({ "uncoveredFiles": uncovered }),
        )])
        .remove(0);
        scope.clone_into(&mut r.scope);
        r
    };
    assert!(reviewed(&run("", &[]), Some("src/a/x.rs")));
    assert!(reviewed(&run("src/a", &[]), Some("src/a/x.rs")));
    assert!(!reviewed(&run("src/a", &[]), Some("src/ab/x.rs")));
    assert!(!reviewed(&run("", &["src/a/x.rs"]), Some("src/a/x.rs")));
    assert!(reviewed(&run("", &[]), None));
    assert!(!reviewed(&run("src/a", &[]), None));
}

#[test]
fn a_records_path_is_a_pathspec_whose_globs_match() {
    for (spec, file, want) in [
        ("", "any/file.rs", true),
        ("src", "src/a.rs", true),
        ("src", "srcx/a.rs", false),
        ("src/*.rs", "src/a.rs", true),
        ("src/*.rs", "src/x/a.rs", false),
        ("src/*.rs", "src/a.ts", false),
        ("src/**/*.rs", "src/a.rs", true),
        ("src/**/*.rs", "src/x/y/a.rs", true),
        ("src/**", "src/x/y/a.ts", true),
        ("src/?.rs", "src/a.rs", true),
        ("src/?.rs", "src/ab.rs", false),
        ("crates/*", "crates/core/src/lib.rs", true),
        ("a.b/*.rs", "aXb/c.rs", false),
        ("a(b)/*", "a(b)/c", true),
    ] {
        assert_eq!(in_pathspec(spec, file), want, "{spec} ~ {file}");
    }
}
