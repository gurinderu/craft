//! `craft review | triage recover` over a run the binary finished whose record did not land: the
//! record is filed again through `submit --resume`, and the ending is the step that re-file
//! printed — a brief recovery answers by the brief status that follows it (realm @nick/craft,
//! nodes #522, #731).
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the fixture fails the test loudly, like the tests it serves"
)]

use std::path::Path;
use std::process::Command;

use craft_review::filing::{Call, Ctx, Host, WriteError, Writer};
use serde_json::{Value, json};

/// A store that takes no write.
struct Down;

impl Writer for Down {
    fn write(&self, _: &Call<'_>) -> Result<Value, WriteError> {
        Err(WriteError::Broken("the store is down".into()))
    }
}

fn craft(home: &Path, args: &[&str]) -> Value {
    let out = Command::new(env!("CARGO_BIN_EXE_craft"))
        .args(args)
        .env("HOME", home)
        .env_remove("CLAUDE_PLUGIN_ROOT")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

/// A review run in `run` the binary finished with `Approve` whose record the store did not take.
fn finished_unfiled(run: &Path, repo: &Path) {
    std::fs::create_dir_all(run).unwrap();
    let state: craft_review::state::RunState = serde_json::from_value(json!({
        "version": craft_review::state::STATE_VERSION,
        "context": {"repo": repo, "base": "b", "spec": "", "craftRoot": null, "craftVersion": null},
        "diff": {"base": "b", "mergeBase": "m", "head": "h", "dirty": false, "files": [], "stat": "", "log": ""},
        "tracks": [], "light": false, "delta": false, "phase": "done", "tasks": [], "verdict": "Approve",
        "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
        "findings": [], "settled": [], "notes": [], "notRun": [], "chain": {"round": 1}
    }))
    .unwrap();
    craft_review::state::save(run, &state).unwrap();
    let ctx = Ctx {
        repo: repo.display().to_string(),
        root: Some(String::new()),
        craft_version: "9.9.9".into(),
        ..Ctx::default()
    };
    let pending = json!({"run": run, "done": false, "tasks": [], "phase": "verify"});
    craft_review::filing::open(run, ctx, "", &pending, &Down);
    let done = json!({"run": run, "done": true, "verdict": "Approve", "line": "Approve",
        "report": run.join("report.md"), "findings": [], "notRun": []});
    let host = Host {
        agents: Some(1),
        output_tokens: None,
        output_tokens_scope: None,
        resume: false,
        session: String::new(),
    };
    let said = craft_review::filing::submitted(run, &done, &host, Vec::new(), &Down).unwrap();
    assert_eq!(said["record"], json!("failed"), "{said}");
}

fn rows(home: &Path) -> usize {
    std::fs::read_to_string(home.join(".craft/runs/index.jsonl"))
        .unwrap_or_default()
        .lines()
        .count()
}

#[test]
fn a_finished_review_whose_record_did_not_land_is_filed_again_and_ends_as_that_left_it() {
    let home = tempfile::tempdir().unwrap();
    let (run, repo) = (home.path().join("run"), home.path().join("repo"));
    std::fs::create_dir_all(&repo).unwrap();
    finished_unfiled(&run, &repo);
    let run = run.display().to_string();
    let got = craft(home.path(), &["review", "recover", "--run", &run]);
    assert_eq!(got["ending"], json!("finished"), "{got}");
    assert_eq!(got["step"]["verdict"], json!("Approve"), "{got}");
    assert_eq!(
        got["step"]["filing"]["record"],
        json!("filed"),
        "the re-file's step: {got}"
    );
    assert_eq!(rows(home.path()), 1);
    // Filed now: a brief recovery answers by the brief status, nothing filed twice.
    let brief = craft(
        home.path(),
        &["review", "recover", "--run", &run, "--brief"],
    );
    assert_eq!(brief["ending"], json!("unread"), "{brief}");
    assert_eq!(
        brief["brief"]["filing"]["record"],
        json!("filed"),
        "{brief}"
    );
    assert_eq!(rows(home.path()), 1);
}

#[test]
fn a_brief_recovery_files_the_record_again_before_it_reads_the_brief_status() {
    let home = tempfile::tempdir().unwrap();
    let (run, repo) = (home.path().join("run"), home.path().join("repo"));
    std::fs::create_dir_all(&repo).unwrap();
    finished_unfiled(&run, &repo);
    let run = run.display().to_string();
    let brief = craft(
        home.path(),
        &["review", "recover", "--run", &run, "--brief"],
    );
    assert_eq!(brief["ending"], json!("unread"), "{brief}");
    assert_eq!(
        brief["brief"]["filing"]["record"],
        json!("filed"),
        "{brief}"
    );
    assert_eq!(rows(home.path()), 1);
}

/// A triage of an empty report in `home`, run to its plan by the CLI with each task answered
/// (eight rounds at most): its run directory and its last step.
fn triage_finished(home: &Path) -> (String, Value) {
    let (repo, run) = (home.join("repo"), home.join("run"));
    std::fs::create_dir_all(&repo).unwrap();
    let report = repo.join("report.md");
    std::fs::write(&report, "No findings.").unwrap();
    let (repo, run, report) = (
        repo.display().to_string(),
        run.display().to_string(),
        report.display().to_string(),
    );
    let start = ["triage", "start", "--cwd", &repo, "--run-dir", &run];
    let mut step = craft(
        home,
        &[&start[..], &["--report", &report, "--record", "9.9.9"]].concat(),
    );
    for _ in 0..8 {
        let tasks = step.get("tasks").and_then(Value::as_array).cloned();
        let Some(tasks) = tasks.filter(|_| step.get("done") != Some(&json!(true))) else {
            break;
        };
        for t in tasks {
            let kind = t.get("kind").and_then(Value::as_str);
            let answer = if kind == Some("plan") {
                json!({"plan_markdown": "BODY", "summary": "S", "ledger": []})
            } else {
                json!({"source": "review", "findings": []})
            };
            let file = t.get("answerFile").and_then(Value::as_str).unwrap();
            std::fs::write(file, answer.to_string()).unwrap();
        }
        step = craft(home, &["triage", "submit", "--run", &run]);
    }
    (run, step)
}

#[test]
fn a_finished_triage_whose_record_did_not_land_is_filed_again_by_its_recovery() {
    let home = tempfile::tempdir().unwrap();
    // The store is a file: the triage's record cannot land.
    let store = home.path().join(".craft/runs");
    std::fs::create_dir_all(store.parent().unwrap()).unwrap();
    std::fs::write(&store, "not a directory").unwrap();
    let (run, done) = triage_finished(home.path());
    assert_eq!(done["filing"]["record"], json!("failed"), "{done}");
    std::fs::remove_file(&store).unwrap();
    let got = craft(home.path(), &["triage", "recover", "--run", &run]);
    assert_eq!(got["ending"], json!("finished"), "{got}");
    assert_eq!(got["step"]["filing"]["record"], json!("filed"), "{got}");
    assert_eq!(rows(home.path()), 1);
}
