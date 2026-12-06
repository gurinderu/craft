//! What the Claude Code driver's observations do to a run across its steps (realm @nick/craft,
//! node #841), through the real `craft triage start | note | submit`: an agent retired in one
//! Workflow session tried again on its own name once another resumes the run, the deadlines a
//! note kept abandoning their tasks when the round is submitted — a resume's submit too —, a note
//! that lands after its round's submit changing nothing, and a note whose notes cannot be written
//! keeping no observation it could not account for.
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "fixture setup and JSON assertions fail loudly"
)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

const LEAN: &str = "craft:review-task";
const RUST: &str = "craft:rust-reviewer";

struct Run {
    _dir: tempfile::TempDir,
    home: PathBuf,
    run: PathBuf,
}

impl Run {
    fn craft(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_craft"))
            .args(args)
            .env("HOME", &self.home)
            .output()
            .unwrap()
    }

    fn ok(&self, args: &[&str]) -> Value {
        let out = self.craft(args);
        assert!(
            out.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice(&out.stdout).unwrap()
    }

    fn at(&self) -> &str {
        self.run.to_str().unwrap()
    }

    fn submit(&self, extra: &[&str]) -> Value {
        let mut args = vec!["triage", "submit", "--run", self.at()];
        args.extend_from_slice(extra);
        self.ok(&args)
    }

    fn note(&self, observed: &str) -> Output {
        self.craft(&["triage", "note", "--run", self.at(), "--observed", observed])
    }

    fn state(&self) -> Value {
        serde_json::from_str(&std::fs::read_to_string(self.run.join("state.json")).unwrap())
            .unwrap()
    }

    fn task(&self, id: &str) -> Value {
        self.state()["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["id"] == id)
            .cloned()
            .unwrap()
    }
}

/// A triage started over a one-finding report, and the id of its first task.
fn started() -> (Run, Value) {
    let dir = tempfile::tempdir().unwrap();
    let (home, repo, run) = (
        dir.path().join("home"),
        dir.path().join("repo"),
        dir.path().join("run"),
    );
    std::fs::create_dir_all(&repo).unwrap();
    let report = repo.join("report.md");
    std::fs::write(&report, "- [High] src/a.rs:1 — a finding\n").unwrap();
    let r = Run {
        _dir: dir,
        home,
        run,
    };
    let step = r.ok(&[
        "triage",
        "start",
        "--cwd",
        repo.to_str().unwrap(),
        "--run-dir",
        r.at(),
        "--report",
        report.to_str().unwrap(),
    ]);
    (r, step)
}

fn first_id(step: &Value) -> String {
    step["tasks"][0]["id"].as_str().unwrap().to_owned()
}

fn obs(round: u32, tasks: &Value) -> String {
    serde_json::json!({"round": round, "tasks": tasks}).to_string()
}

#[test]
fn an_agent_retired_in_one_session_is_planned_on_its_own_name_once_another_resumes() {
    let (r, first) = started();
    let id = first_id(&first);
    assert_eq!(first["tasks"][0]["plan"]["agent"], LEAN, "{first}");
    let missing = format!("Error: Agent type '{LEAN}' not found");
    let fell = serde_json::json!([
        {"id": id, "on": "named", "agent": LEAN, "got": "threw", "said": missing},
        {"id": id, "on": "default", "agent": LEAN, "got": "empty"},
    ]);
    let retried = r.submit(&["--observed", &obs(1, &fell)]);
    assert_eq!(
        retried["tasks"][0]["plan"]["insteadOf"], LEAN,
        "retired in this session: {retried}"
    );
    let resumed = r.submit(&["--resume"]);
    assert_eq!(
        resumed["tasks"][0]["plan"]["agent"], LEAN,
        "a resume is another session, whose agents may launch: {resumed}"
    );
}

#[test]
fn a_deadline_a_note_kept_abandons_its_task_when_a_resume_submits_the_round() {
    let (r, first) = started();
    let id = first_id(&first);
    let late = serde_json::json!([{"id": id, "on": "named", "agent": LEAN, "got": "deadline"}]);
    assert!(r.note(&obs(1, &late)).status.success());
    // The Workflow is cut here; another session resumes the run with nothing of its own seen.
    r.submit(&["--resume"]);
    assert_eq!(r.task(&id)["abandoned"], true, "{}", r.task(&id));
}

/// A round set aside that the submit took and cannot read, nor give its set-aside name back, fails
/// the Claude Code driver's submit before the kind's step runs: the run's state stands as it was,
/// the file stays taken, and the next submit folds the round in — its deadline abandoning the task.
#[test]
fn a_submit_over_a_round_set_aside_that_cannot_be_read_nor_renamed_back_runs_no_step() {
    let (r, first) = started();
    let id = first_id(&first);
    let taken = r.run.join("host-observed.taken-0-0-0.json");
    std::fs::write(&taken, "{not json").unwrap();
    // A directory that is not empty at its set-aside name: no file can be renamed over it.
    let back = r.run.join("host-observed.aside-0-0-0.json");
    std::fs::create_dir_all(back.join("held")).unwrap();
    let before = std::fs::read(r.run.join("state.json")).unwrap();
    let out = r.craft(&["triage", "submit", "--run", r.at()]);
    assert!(
        !out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    assert_eq!(
        std::fs::read(r.run.join("state.json")).unwrap(),
        before,
        "the kind's step never ran"
    );
    assert!(taken.exists(), "still taken");
    std::fs::remove_dir_all(&back).unwrap();
    let late = serde_json::json!([{"id": id, "on": "named", "agent": LEAN, "got": "deadline"}]);
    std::fs::write(&taken, obs(1, &late)).unwrap();
    r.submit(&["--resume"]);
    assert_eq!(r.task(&id)["abandoned"], true, "{}", r.task(&id));
    assert!(!taken.exists(), "taken and forgotten");
}

#[test]
fn a_note_that_lands_after_its_rounds_submit_changes_nothing() {
    let (r, first) = started();
    let id = first_id(&first);
    let one = serde_json::json!([
        {"id": id, "on": "named", "agent": RUST, "got": "empty"},
        {"id": id, "on": "default", "agent": RUST},
    ]);
    assert!(r.note(&obs(1, &one)).status.success());
    r.submit(&["--observed", &obs(1, &one)]);
    let held: Value = r.state()["degraded"].clone();
    assert_eq!(held.as_array().unwrap().len(), 1, "{held}");
    // A note step of round 1 still in flight when its submit went: more of the round, said late.
    let more = serde_json::json!([
        {"id": id, "on": "named", "agent": RUST, "got": "empty"},
        {"id": id, "on": "default", "agent": RUST},
        {"id": "other", "on": "named", "agent": RUST, "got": "empty"},
        {"id": "other", "on": "default", "agent": RUST},
    ]);
    assert!(r.note(&obs(1, &more)).status.success());
    assert!(!r.run.join("host-observed.json").exists());
    assert!(!r.run.join("host-degraded.json").exists());
    r.submit(&[]);
    assert_eq!(r.state()["degraded"], held, "no second word on round 1");
}

#[test]
fn a_note_whose_notes_cannot_be_written_keeps_no_observation_and_a_retry_says_it() {
    let (r, first) = started();
    let id = first_id(&first);
    let fell = serde_json::json!([
        {"id": id, "on": "named", "agent": RUST, "got": "empty"},
        {"id": id, "on": "default", "agent": RUST},
    ]);
    let notes = r.run.join("host-degraded.json");
    std::fs::create_dir_all(&notes).unwrap();
    assert!(!r.note(&obs(1, &fell)).status.success());
    assert!(
        !r.run.join("host-observed.json").exists(),
        "observations kept without their notes"
    );
    std::fs::remove_dir(&notes).unwrap();
    let again = r.note(&obs(1, &fell));
    assert!(again.status.success());
    let kept: Value = serde_json::from_slice(&again.stdout).unwrap();
    let said = kept["kept"].to_string();
    assert!(
        said.contains("round 1: 1 task(s) on `craft:rust-reviewer`"),
        "{kept}"
    );
}

#[test]
fn the_observations_of_one_submit_are_not_written_back_by_a_later_round_one_note() {
    // A later session's round 1 is not the first session's: after a resume its notes are kept.
    let (r, first) = started();
    let id = first_id(&first);
    let one = serde_json::json!([
        {"id": id, "on": "named", "agent": RUST, "got": "empty"},
        {"id": id, "on": "default", "agent": RUST},
    ]);
    r.submit(&["--observed", &obs(1, &one)]);
    r.submit(&["--resume"]);
    assert!(r.note(&obs(1, &one)).status.success());
    assert!(
        Path::new(&r.run.join("host-observed.json")).exists(),
        "the resumed session's round 1 is kept"
    );
}

/// Waiting, across processes, for a note step as for a submit.
#[test]
fn a_note_started_while_another_process_holds_the_lock_waits_then_lands() {
    let (r, first) = started();
    let id = first_id(&first);
    let fell = serde_json::json!([
        {"id": id, "on": "named", "agent": RUST, "got": "empty"},
        {"id": id, "on": "default", "agent": RUST},
    ]);
    let lock = std::fs::File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(r.run.join("host-observed.lock"))
        .unwrap();
    lock.lock().unwrap();
    let began = std::time::Instant::now();
    let note = Command::new(env!("CARGO_BIN_EXE_craft"))
        .args([
            "triage",
            "note",
            "--run",
            r.at(),
            "--observed",
            &obs(1, &fell),
        ])
        .env("HOME", &r.home)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert!(
        !r.run.join("host-observed.json").exists(),
        "nothing written while the lock is held"
    );
    drop(lock);
    let out = note.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(began.elapsed() >= std::time::Duration::from_millis(300));
    assert!(
        r.run.join("host-observed.json").exists(),
        "kept once let go"
    );
    let kept: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(kept["kept"].as_array().unwrap().len(), 1, "{kept}");
}

/// Waiting, across processes: a submit started while another process holds the run's lock does
/// nothing until it is let go, then lands. That it keeps the lock through the kind's step is
/// pinned in process (`src/observed/tests.rs`).
#[test]
fn a_submit_started_while_another_process_holds_the_lock_waits_then_lands() {
    let (r, first) = started();
    let id = first_id(&first);
    let late = serde_json::json!([{"id": id, "on": "named", "agent": LEAN, "got": "deadline"}]);
    let lock = std::fs::File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(r.run.join("host-observed.lock"))
        .unwrap();
    lock.lock().unwrap();
    let submit = Command::new(env!("CARGO_BIN_EXE_craft"))
        .args([
            "triage",
            "submit",
            "--run",
            r.at(),
            "--observed",
            &obs(1, &late),
        ])
        .env("HOME", &r.home)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert_eq!(
        r.task(&id)["state"],
        "pending",
        "nothing submitted while the lock is held"
    );
    drop(lock);
    let out = submit.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(r.task(&id)["abandoned"], true, "{}", r.task(&id));
}
