//! `craft review | triage | audit note`: a round's degraded notes kept in the run as a host says
//! them, a note said again in place of the one it replaces, a directory with no run and a run that
//! is done refused — and a note taken by the resume of a real review, triage and audit (realm
//! @nick/craft, nodes #752, #762).
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "fixture setup and JSON assertions fail loudly"
)]

use std::path::Path;
use std::process::{Command, Output};

use serde_json::Value;

fn craft(home: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_craft"))
        .args(args)
        .env("HOME", home)
        .env("CRAFT_CODE_GRAPH", "")
        .output()
        .unwrap()
}

fn ok(home: &Path, args: &[&str]) -> Value {
    let out = craft(home, args);
    assert!(
        out.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

fn kept(run: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(run.join("host-degraded.json")).unwrap()).unwrap()
}

#[test]
fn each_kind_keeps_a_note_and_says_it_again_in_place_of_the_one_it_replaces() {
    for kind in ["review", "triage", "audit"] {
        let d = tempfile::tempdir().unwrap();
        let run = d.path().join("run");
        std::fs::create_dir_all(&run).unwrap();
        std::fs::write(run.join("state.json"), "{}").unwrap();
        let at = run.to_str().unwrap();
        let first = ok(
            d.path(),
            &[
                kind,
                "note",
                "--run",
                at,
                "--degraded",
                "round 1: 1 task(s)",
            ],
        );
        assert_eq!(
            first["kept"],
            serde_json::json!(["round 1: 1 task(s)"]),
            "{kind}"
        );
        assert_eq!(first["run"], at, "{kind}");
        let again = [
            kind,
            "note",
            "--run",
            at,
            "--degraded",
            "round 1: 2 task(s)",
            "--replaces",
            "round 1: 1 task(s)",
        ];
        assert_eq!(
            ok(d.path(), &again)["kept"],
            serde_json::json!(["round 1: 2 task(s)"]),
            "{kind}"
        );
        assert_eq!(
            kept(&run),
            serde_json::json!(["round 1: 2 task(s)"]),
            "{kind}"
        );
    }
}

#[test]
fn a_directory_with_no_run_is_refused_and_keeps_nothing() {
    let d = tempfile::tempdir().unwrap();
    let out = craft(
        d.path(),
        &[
            "triage",
            "note",
            "--run",
            d.path().to_str().unwrap(),
            "--degraded",
            "round 1: x",
        ],
    );
    assert_eq!(out.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("holds no run (no state.json)"),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(!d.path().join("host-degraded.json").exists());
}

/// A note kept in the real run of `kind` in `run`, then taken by its resume's submit: in its state,
/// the file gone. Returns the step that submit printed.
fn taken_by_resume(kind: &str, home: &Path, run: &Path) -> Value {
    let at = run.to_str().unwrap();
    let note = format!("round 1: kept as it arose in a {kind}");
    ok(home, &[kind, "note", "--run", at, "--degraded", &note]);
    assert_eq!(kept(run), serde_json::json!([note]), "{kind}");
    let step = ok(home, &[kind, "submit", "--run", at, "--resume"]);
    let state: Value =
        serde_json::from_str(&std::fs::read_to_string(run.join("state.json")).unwrap()).unwrap();
    assert_eq!(
        state["degraded"],
        serde_json::json!([note]),
        "{kind}: {state}"
    );
    assert!(
        !run.join("host-degraded.json").exists(),
        "{kind}: forgotten once the state holds it"
    );
    step
}

fn git(dir: &Path, args: &[&str]) {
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
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn a_note_kept_in_a_real_triage_is_taken_by_its_resume_and_refused_once_it_is_done() {
    let d = tempfile::tempdir().unwrap();
    let (home, repo, run) = (
        d.path().join("home"),
        d.path().join("repo"),
        d.path().join("run"),
    );
    std::fs::create_dir_all(&repo).unwrap();
    let report = repo.join("report.md");
    std::fs::write(&report, "No findings.").unwrap();
    let (r, at) = (repo.to_str().unwrap(), run.to_str().unwrap());
    let started = ok(
        &home,
        &[
            "triage",
            "start",
            "--cwd",
            r,
            "--run-dir",
            at,
            "--report",
            report.to_str().unwrap(),
        ],
    );
    assert_eq!(started["done"], false, "{started}");
    let mut step = taken_by_resume("triage", &home, &run);
    for _ in 0..8 {
        if step["done"] == true {
            break;
        }
        for task in step["tasks"].as_array().unwrap() {
            let answer = match task["kind"].as_str().unwrap() {
                "gatherReport" => serde_json::json!({"source": "review", "findings": []}),
                "plan" => {
                    serde_json::json!({"plan_markdown": "BODY", "summary": "SUM", "ledger": []})
                }
                other => panic!("an unexpected task {other}: {task}"),
            };
            std::fs::write(task["answerFile"].as_str().unwrap(), answer.to_string()).unwrap();
        }
        step = ok(&home, &["triage", "submit", "--run", at]);
    }
    assert_eq!(step["done"], true, "{step}");
    let out = craft(
        &home,
        &["triage", "note", "--run", at, "--degraded", "late"],
    );
    assert_eq!(out.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("is done: no note was kept"),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(!run.join("host-degraded.json").exists());
}

#[test]
fn a_note_kept_in_a_real_review_is_taken_by_its_resume() {
    let d = tempfile::tempdir().unwrap();
    let (home, code, run) = (
        d.path().join("home"),
        d.path().join("repo"),
        d.path().join("run"),
    );
    std::fs::create_dir_all(code.join("src")).unwrap();
    git(&code, &["init", "-q", "-b", "main"]);
    std::fs::write(code.join("README.md"), "x\n").unwrap();
    git(&code, &["add", "."]);
    git(&code, &["commit", "-qm", "init"]);
    git(&code, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    std::fs::write(code.join("src/lib.rs"), "pub fn f() -> u8 { 1 }\n").unwrap();
    git(&code, &["add", "."]);
    git(&code, &["commit", "-qm", "feat: add f"]);
    let started = ok(
        &home,
        &[
            "review",
            "start",
            "--no-recall",
            "--no-gate",
            "--cwd",
            code.to_str().unwrap(),
            "--run-dir",
            run.to_str().unwrap(),
        ],
    );
    assert_eq!(started["done"], false, "{started}");
    taken_by_resume("review", &home, &run);
}

#[test]
fn a_note_kept_in_a_real_audit_is_taken_by_its_resume() {
    let d = tempfile::tempdir().unwrap();
    let (home, repo, run) = (
        d.path().join("home"),
        d.path().join("repo"),
        d.path().join("run"),
    );
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-q"]);
    std::fs::write(repo.join("a.py"), "x = 1\n").unwrap();
    git(&repo, &["add", "-A"]);
    let started = ok(
        &home,
        &[
            "audit",
            "start",
            "--cwd",
            repo.to_str().unwrap(),
            "--run-dir",
            run.to_str().unwrap(),
        ],
    );
    assert_eq!(started["done"], false, "{started}");
    taken_by_resume("audit", &home, &run);
}
