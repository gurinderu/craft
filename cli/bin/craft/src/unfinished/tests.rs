//! The INCOMPLETE record of a stopped run filed from its directory, once a stop, into the real
//! store; a finished run, one that files no record and a directory with no run file nothing; a run
//! with no directory is keyed to the repository named.

use std::path::{Path, PathBuf};

use craft_review::filing::StoreWriter;
use serde_json::{Value, json};

use super::{Cause, Kind, UnfinishedArgs, filed_by};

fn args(run: Option<&Path>) -> UnfinishedArgs {
    UnfinishedArgs {
        run: run.map(Path::to_path_buf),
        cwd: PathBuf::from("."),
        cause: Some(Cause::Limit),
        refused: None,
        lost: None,
        harness: false,
        limit: None,
        output_tokens: Some(40),
        craft_version: None,
        record_root: None,
        via: None,
    }
}

pub(crate) fn triage(dir: &Path, repo: &Path, phase: craft_triage::run::Phase, record: bool) {
    let s = craft_triage::state::TriageState {
        version: craft_triage::state::STATE_VERSION,
        cwd: repo.to_path_buf(),
        args: craft_triage::run::Args {
            craft_version: "0.62.0".into(),
            record: record.then(|| craft_triage::run::Recording {
                id: "run-7".into(),
                ..craft_triage::run::Recording::default()
            }),
            ..craft_triage::run::Args::default()
        },
        phase,
        tasks: Vec::new(),
        seen: craft_triage::state::Seen::default(),
        degraded: Vec::new(),
        notes: Vec::new(),
        stopped: None,
        recovered_stop: None,
    };
    craft_triage::state::save(dir, &s).unwrap();
}

pub(crate) fn rows(store: &Path) -> Vec<Value> {
    std::fs::read_to_string(store.join("index.jsonl"))
        .unwrap_or_default()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

pub(crate) fn store_of(store: &Path) -> StoreWriter {
    StoreWriter {
        store: Some(store.to_path_buf()),
    }
}

#[test]
fn a_stopped_triage_files_one_incomplete_record_of_its_stop_however_often_asked() {
    let (dir, repo, store) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    triage(
        dir.path(),
        repo.path(),
        craft_triage::run::Phase::Validate,
        true,
    );
    let w = store_of(store.path());
    let a = args(Some(dir.path()));
    let first = filed_by(Kind::Triage, &a, &w).unwrap();
    assert_eq!(first["filed"], json!(true), "{first}");
    let file = first["file"].as_str().unwrap();
    let rec: Value = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    assert_eq!(
        (
            &rec["name"],
            &rec["verdict"],
            &rec["craftVersion"],
            &rec["outputTokens"]
        ),
        (
            &json!("triage-findings"),
            &json!("INCOMPLETE"),
            &json!("0.62.0"),
            &json!(40)
        )
    );
    assert_eq!(
        rec["notRun"],
        json!([
            "the craft binary did not finish the run",
            "stopped: the usage limit was reached"
        ])
    );
    assert!(
        rec["filingId"]
            .as_str()
            .unwrap()
            .starts_with("run-7#unfinished-"),
        "{rec}"
    );
    let again = filed_by(Kind::Triage, &a, &w).unwrap();
    assert_eq!(again["file"], first["file"], "the same stop: {again}");
    assert_eq!(rows(store.path()).len(), 1);
    // The run moved on and stopped again: that stop is its own.
    triage(
        dir.path(),
        repo.path(),
        craft_triage::run::Phase::Plan,
        true,
    );
    let later = filed_by(Kind::Triage, &a, &w).unwrap();
    assert_ne!(later["file"], first["file"], "{later}");
    assert_eq!(rows(store.path()).len(), 2);
}

#[test]
fn a_finished_run_one_that_files_no_record_and_no_run_file_nothing() {
    let (dir, repo, store) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let w = store_of(store.path());
    let a = args(Some(dir.path()));
    let none = filed_by(Kind::Audit, &a, &w).unwrap_err().to_string();
    assert!(none.contains("holds no run"), "{none}");
    triage(
        dir.path(),
        repo.path(),
        craft_triage::run::Phase::Done,
        true,
    );
    let done = filed_by(Kind::Triage, &a, &w).unwrap();
    assert_eq!(done["filed"], json!(false));
    assert!(
        done["why"].as_str().unwrap().contains("finished the run"),
        "{done}"
    );
    triage(
        dir.path(),
        repo.path(),
        craft_triage::run::Phase::Gather,
        false,
    );
    let unrecorded = filed_by(Kind::Triage, &a, &w).unwrap();
    assert!(
        unrecorded["why"]
            .as_str()
            .unwrap()
            .contains("without --record"),
        "{unrecorded}"
    );
    // A review's directory whose run keeps no telemetry of its own.
    let review = filed_by(Kind::Review, &a, &w).unwrap();
    assert_eq!(review["filed"], json!(false), "{review}");
    assert!(rows(store.path()).is_empty());
}

#[test]
fn a_write_the_store_refused_is_said_lost() {
    let (dir, repo, store) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    triage(
        dir.path(),
        repo.path(),
        craft_triage::run::Phase::Gather,
        true,
    );
    std::fs::create_dir(store.path().join("index.jsonl")).unwrap();
    let got = filed_by(
        Kind::Triage,
        &args(Some(dir.path())),
        &store_of(store.path()),
    )
    .unwrap();
    assert_eq!(got["filed"], json!(false), "{got}");
    assert!(
        got["lost"][0]
            .as_str()
            .unwrap()
            .starts_with("the run record — "),
        "{got}"
    );
}

mod cli_run;
mod held;
pub(crate) mod kinds;
mod landed;
mod linked;
mod locked;
mod lost;
mod raced;
mod waits;
