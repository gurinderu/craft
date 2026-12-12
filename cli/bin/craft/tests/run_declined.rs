//! `craft review run --run` whose resume the binary refuses having taken nothing of the run — its
//! checkout moved, or gone — through the real binary and its real submit: answered as that
//! refusal, never recovered as a lost step, so no INCOMPLETE record is filed and the run is not
//! marked stopped, and no resume that would fail the same way is offered.
#![cfg(unix)]
#![expect(
    clippy::unwrap_used,
    reason = "the fixture helpers fail the test loudly, like the tests they serve"
)]

mod common;

use std::path::Path;
use std::process::{Command, Output};

use serde_json::Value;

fn git(dir: &Path, args: &[&str]) {
    let ok = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.com")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.com")
        .output()
        .unwrap();
    assert!(ok.status.success(), "git {args:?}");
}

fn craft(home: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_craft"))
        .args(args)
        .env("HOME", home)
        .env("CRAFT_CODE_GRAPH", "")
        .env_remove("CLAUDE_PLUGIN_ROOT")
        .env_remove("CRAFT_ROOT")
        .output()
        .unwrap()
}

/// A review started recording over a branch that adds `src/lib.rs`: its repository and run.
fn started(tmp: &Path) -> (std::path::PathBuf, std::path::PathBuf) {
    let (code, run) = (tmp.join("repo"), tmp.join("run"));
    std::fs::create_dir_all(code.join("src")).unwrap();
    git(&code, &["init", "-q", "-b", "main"]);
    std::fs::write(code.join("README.md"), "x\n").unwrap();
    git(&code, &["add", "."]);
    git(&code, &["commit", "-qm", "init"]);
    git(&code, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    std::fs::write(code.join("src/lib.rs"), "pub fn f() -> u8 { 1 }\n").unwrap();
    git(&code, &["add", "."]);
    git(&code, &["commit", "-qm", "feat: add f"]);
    let mut args = vec!["review", "start", "--run-dir", run.to_str().unwrap()];
    args.extend(["--base", "origin/main", "--no-recall", "--no-gate"]);
    args.extend(["--record", "9.9.9", "--cwd", code.to_str().unwrap()]);
    let out = craft(tmp, &args);
    assert!(out.status.success(), "{out:?}");
    (code, run)
}

/// The native review resumed over `run`, its tasks' host a stand-in that must not run.
fn resumed(tmp: &Path, run: &Path) -> Output {
    let host = tmp.join("codex");
    common::write_executable(&host, "#!/bin/sh\necho 'no task may run' >&2\nexit 1\n").unwrap();
    let checkout = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let mut args = vec!["review", "run", "--backend", "codex", "--run"];
    args.extend([run.to_str().unwrap(), "--host-bin", host.to_str().unwrap()]);
    args.extend(["--craft-root", checkout.to_str().unwrap()]);
    craft(tmp, &args)
}

/// The INCOMPLETE review records the store under `home` holds.
fn incomplete(home: &Path) -> Vec<Value> {
    let Ok(dir) = std::fs::read_dir(home.join(".craft/runs")) else {
        return Vec::new();
    };
    dir.map(|e| e.unwrap().path())
        .filter(|p| p.to_string_lossy().ends_with("-workflow-review.json"))
        .map(|p| serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap())
        .filter(|r: &Value| r["verdict"] == "INCOMPLETE")
        .collect()
}

/// The resume was answered as the refusal `said`: nothing filed, nothing marked, no resume.
fn declined(tmp: &Path, run: &Path, out: &Output, said: &str) {
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(
        out.status.code(),
        Some(1),
        "{stdout}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        stdout.contains(&format!("review could not resume: {said}")),
        "{stdout}"
    );
    for unsaid in ["To resume it", "review stopped (the binary reports"] {
        assert!(!stdout.contains(unsaid), "{unsaid}: {stdout}");
    }
    assert!(incomplete(tmp).is_empty(), "{:?}", incomplete(tmp));
    assert!(!craft_step::recovered::marked(run), "not marked");
}

#[test]
fn a_review_resumed_over_a_moved_checkout_is_answered_as_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let (code, run) = started(tmp.path());
    std::fs::write(code.join("src/lib.rs"), "pub fn f() -> u8 { 2 }\n").unwrap();
    git(&code, &["commit", "-qam", "fix: f"]);
    let out = resumed(tmp.path(), &run);
    declined(
        tmp.path(),
        &run,
        &out,
        "HEAD moved since this run stopped (",
    );
}

#[test]
fn a_review_resumed_over_a_checkout_that_is_gone_is_answered_as_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let (code, run) = started(tmp.path());
    std::fs::remove_dir_all(&code).unwrap();
    let out = resumed(tmp.path(), &run);
    declined(tmp.path(), &run, &out, "git rev-parse HEAD failed: ");
}

/// A resume whose step failed writing the run's state is no refusal: it is recovered as a lost
/// step — the run stopped where it stands, its INCOMPLETE record filed —, the OS's error said.
#[test]
fn a_review_resume_that_could_not_write_its_state_is_recovered() {
    let tmp = tempfile::tempdir().unwrap();
    let (_code, run) = started(tmp.path());
    std::fs::create_dir_all(run.join("state.json.tmp")).unwrap();
    let out = resumed(tmp.path(), &run);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{stdout}");
    assert!(
        stdout.contains("review stopped (the binary reports round 1, phase scout): writing ")
            && stdout.contains("state.json.tmp: "),
        "{stdout}"
    );
    assert!(!stdout.contains("review could not resume"), "{stdout}");
    assert_eq!(incomplete(tmp.path()).len(), 1, "{stdout}");
}

/// A resume that opened a segment of the run's filing before its step refused — its stopped
/// part's record had not landed, so the resume set that part aside — took something of the run: it
/// is recovered and the run marked, never answered as a refusal the next resume would pass over.
/// The segment it opened took no step, so it files no INCOMPLETE record of its own: the part it
/// set aside is the stop's one record, still pending here, and the answer names the resume that
/// files it (realm @nick/craft, nodes #875, #883).
#[test]
fn a_review_resume_that_opened_a_segment_before_its_refusal_is_recovered() {
    let tmp = tempfile::tempdir().unwrap();
    let (code, run) = started(tmp.path());
    let filing = run.join("filing.json");
    let mut f: Value = serde_json::from_str(&std::fs::read_to_string(&filing).unwrap()).unwrap();
    // A stopped part whose record did not land.
    f["finished"] = serde_json::json!({"run": run, "done": false, "stopped": true,
        "verdict": "INCOMPLETE", "line": "INCOMPLETE — stopped"});
    f["record"] = serde_json::json!("failed");
    std::fs::write(&filing, f.to_string()).unwrap();
    let before = f["segment"].clone();
    std::fs::write(code.join("src/lib.rs"), "pub fn f() -> u8 { 2 }\n").unwrap();
    git(&code, &["commit", "-qam", "fix: f"]);
    let out = resumed(tmp.path(), &run);
    let stdout = String::from_utf8_lossy(&out.stdout);
    let after: Value = serde_json::from_str(&std::fs::read_to_string(&filing).unwrap()).unwrap();
    assert_ne!(after["segment"], before, "the resume opened a segment");
    assert_eq!(out.status.code(), Some(1), "{stdout}");
    assert!(
        stdout.contains("review stopped (the binary reports round 1, phase scout): ")
            && stdout.contains("HEAD moved since this run stopped"),
        "{stdout}"
    );
    // What the resume's re-filing lost is said before the step's own refusal.
    assert!(
        stdout.contains(
            "the step failed, and the run's telemetry: the record of a stopped part of this run — "
        ),
        "{stdout}"
    );
    assert!(!stdout.contains("review could not resume"), "{stdout}");
    assert!(
        stdout
            .contains("1 stopped part(s) of this run still have no record — resume the run again"),
        "{stdout}"
    );
    assert_eq!(incomplete(tmp.path()).len(), 0, "{stdout}");
    assert_eq!(
        after["pending"].as_array().map(Vec::len),
        Some(1),
        "{after}"
    );
    assert!(craft_step::recovered::marked(&run), "marked");
}

/// A resume of a directory that holds no run is refused before any step (exit 2), as a triage's
/// and an audit's are: nothing ran, nothing is filed, and nothing is written into the directory.
#[test]
fn a_review_resume_of_a_directory_with_no_run_is_refused_before_any_step() {
    let tmp = tempfile::tempdir().unwrap();
    let run = tmp.path().join("empty");
    std::fs::create_dir_all(&run).unwrap();
    let out = resumed(tmp.path(), &run);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(2), "{stdout}");
    assert!(
        stdout.contains(&format!(
            "review: {} holds no run (no state.json) to resume. Nothing ran.",
            run.display()
        )),
        "{stdout}"
    );
    assert!(incomplete(tmp.path()).is_empty());
    assert_eq!(
        std::fs::read_dir(&run).unwrap().count(),
        0,
        "nothing written"
    );
}
