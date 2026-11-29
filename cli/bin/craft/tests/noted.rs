//! `craft review | triage | audit note`: a round's degraded notes kept in the run as a host says
//! them, a note said again in place of the one it replaces, and a directory with no run refused —
//! then taken by a real triage's resume (realm @nick/craft, nodes #752, #762).
#![expect(
    clippy::unwrap_used,
    reason = "fixture setup and JSON assertions fail loudly"
)]

use std::path::Path;
use std::process::{Command, Output};

use serde_json::Value;

fn craft(home: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_craft"))
        .args(args)
        .env("HOME", home)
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

#[test]
fn a_note_kept_in_a_real_triage_is_taken_by_its_resume() {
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
    ok(
        &home,
        &[
            "triage",
            "note",
            "--run",
            at,
            "--degraded",
            "round 1: kept as it arose",
        ],
    );
    ok(&home, &["triage", "submit", "--run", at, "--resume"]);
    let state: Value =
        serde_json::from_str(&std::fs::read_to_string(run.join("state.json")).unwrap()).unwrap();
    assert_eq!(
        state["degraded"],
        serde_json::json!(["round 1: kept as it arose"]),
        "{state}"
    );
    assert!(
        !run.join("host-degraded.json").exists(),
        "forgotten once the state holds it"
    );
}
