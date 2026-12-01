use std::fmt::Write as _;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::process::Command;

use serde_json::{Value, json};

use super::{Real, read_head};
use crate::hook::role::reply::judge::World;

const HEAD: &str = "1111111111111111111111111111111111111111";
const OTHER: &str = "2222222222222222222222222222222222222222";

/// A light delta re-review as the CLI files it: index fields and detail fields in one object.
fn run(ts: &str, head: &str) -> Value {
    json!({"ts": ts, "kind": "workflow", "name": "cli-review", "project": "/p", "branch": "b",
        "head": head, "verdict": "Approve", "nested": false, "dirty": false, "lensScope": "delta",
        "depth": "light", "base": OTHER, "notRun": ["x"], "lensRounds": [{}]})
}

/// A store holding `runs` (with their detail files unless `bare`) and the extra raw `lines`.
fn store(runs: &[Value], lines: &[&str], bare: bool) -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    let mut index = String::new();
    for r in runs {
        writeln!(index, "{r}").unwrap();
        let file = format!(
            "{}-{}-{}.json",
            r["ts"].as_str().unwrap(),
            r["kind"].as_str().unwrap(),
            r["name"].as_str().unwrap()
        );
        if !bare {
            std::fs::write(d.path().join(file), r.to_string()).unwrap();
        }
    }
    for l in lines {
        writeln!(index, "{l}").unwrap();
    }
    std::fs::write(d.path().join("index.jsonl"), index).unwrap();
    d
}

fn reads(r: &Value) -> bool {
    read_head(store(std::slice::from_ref(r), &[], false).path(), HEAD).unwrap()
}

#[test]
fn a_finished_light_delta_run_on_the_head_read_it() {
    assert!(reads(&run("2026-12-01T10-00-00Z", HEAD)));
    let mut full = run("2026-12-01T10-00-00Z", HEAD);
    full["name"] = json!("review");
    full["verdict"] = json!("Warning (nothing to review)");
    full["lensRounds"] = json!([]);
    assert!(
        reads(&full),
        "a change with nothing to review is read whole"
    );
}

#[test]
fn a_run_that_did_not_finish_or_read_another_head_did_not() {
    let narrowed: [(&str, Value); 9] = [
        ("head", json!(OTHER)),
        (
            "verdict",
            json!("INCOMPLETE (stopped: the host could not run the tasks)"),
        ),
        ("verdict", json!("Warning (PARTIAL COVERAGE)")),
        ("verdict", json!("")),
        ("partial", json!(true)),
        ("nested", json!(true)),
        ("dirty", json!(true)),
        ("lensRounds", json!([])),
        ("name", json!("rust-audit")),
    ];
    for (k, v) in narrowed {
        let mut r = run("2026-12-01T10-00-00Z", HEAD);
        r[k] = v.clone();
        assert!(!reads(&r), "{k}: {v}");
    }
    let mut kind = run("2026-12-01T10-00-00Z", HEAD);
    kind["kind"] = json!("posthoc");
    assert!(!reads(&kind), "only a workflow run");
    let bare = store(&[run("2026-12-01T10-00-00Z", HEAD)], &[], true);
    assert!(
        !read_head(bare.path(), HEAD).unwrap(),
        "no detail file, no proof"
    );
}

#[test]
fn a_malformed_line_is_passed_over_and_a_later_run_still_found() {
    let s = store(&[run("2026-12-01T10-00-00Z", HEAD)], &[], false);
    let index = s.path().join("index.jsonl");
    let text = std::fs::read_to_string(&index).unwrap();
    std::fs::write(&index, format!("{{broken\n\n{text}")).unwrap();
    assert!(read_head(s.path(), HEAD).unwrap());
}

#[test]
fn a_store_not_yet_written_holds_none_and_an_unreadable_one_is_said() {
    let d = tempfile::tempdir().unwrap();
    assert!(!read_head(d.path(), HEAD).unwrap());
    std::fs::create_dir(d.path().join("index.jsonl")).unwrap();
    read_head(d.path(), HEAD).unwrap_err();
    std::fs::remove_dir(d.path().join("index.jsonl")).unwrap();
    std::fs::write(d.path().join("index.jsonl"), "").unwrap();
    let locked = std::fs::Permissions::from_mode(0o000);
    std::fs::set_permissions(d.path().join("index.jsonl"), locked).unwrap();
    if std::fs::File::open(d.path().join("index.jsonl")).is_err() {
        // Not as root, who opens it anyway.
        read_head(d.path(), HEAD).unwrap_err();
    }
    let homeless = Real { store: None };
    assert!(
        homeless
            .read_head(HEAD)
            .unwrap_err()
            .contains("no ~/.craft/runs")
    );
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.com")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.com")
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}");
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

#[test]
fn git_counts_the_commits_after_a_review_and_names_what_the_checkout_lacks() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path();
    git(r, &["init", "-q", "-b", "main"]);
    let mut commits = Vec::new();
    for f in ["a", "b", "c"] {
        std::fs::write(r.join(f), f).unwrap();
        git(r, &["add", "."]);
        git(r, &["commit", "-qm", f]);
        commits.push(git(r, &["rev-parse", "HEAD"]));
    }
    let (first, head) = (&commits[0], &commits[2]);
    let world = Real { store: None };
    assert_eq!(world.since(r, first, head), Ok(Some(2)));
    assert_eq!(world.since(r, head, head), Ok(Some(0)));
    assert_eq!(
        world.since(r, HEAD, head),
        Ok(None),
        "a commit the checkout lacks"
    );
    assert_eq!(world.since(r, "abc", head), Ok(None), "not a commit name");
    let lost = world.since(r, first, HEAD).unwrap_err();
    assert!(
        lost.contains("111111111111") && lost.contains("not in the checkout"),
        "{lost}"
    );
}
