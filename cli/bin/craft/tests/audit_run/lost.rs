#![expect(
    clippy::unwrap_used,
    reason = "test failures must fail the owning test"
)]
//! `craft audit run` whose submit's response is lost, recovered as `craft audit recover` recovers
//! it (realm @nick/craft, node #731): an audit the binary did not end is stopped where it stands
//! and filed INCOMPLETE once, for the cause the run saw; one whose lock cannot be had is of unknown
//! completion and files nothing.
use craft_review::filing::{StopCause, UNFINISHED};
use serde_json::{Value, json};

use super::fixture::{Bench, read, stdout};

/// The INCOMPLETE records the bench's run store holds.
fn incompletes(b: &Bench) -> Vec<Value> {
    std::fs::read_dir(b.path("home/.craft/runs"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .map(|p| read(&p))
        .filter(|r| r["verdict"] == "INCOMPLETE")
        .collect()
}

/// The one INCOMPLETE record the bench's run store holds.
fn incomplete(b: &Bench) -> Value {
    let records = incompletes(b);
    assert_eq!(records.len(), 1, "{records:?}");
    records.into_iter().next().unwrap()
}

fn lost(b: &Bench, mode: &str, lose: &str) -> std::process::Output {
    b.new_run("codex", mode).env("LOSE", lose).output().unwrap()
}

#[test]
fn an_audit_whose_submit_was_lost_is_stopped_once_for_the_cause_it_saw() {
    // `medium`: the lens round's submit leaves a finding to verify, so it ends no pass.
    for (mode, cause) in [("medium", StopCause::Step), ("limit", StopCause::Limit)] {
        let b = Bench::new();
        let out = lost(&b, mode, "save");
        b.expect(&out, 1);
        let said = stdout(&out);
        for line in [
            "Audit incomplete: ",
            "; the binary reports phase ",
            "The stop's INCOMPLETE record is in the run store.",
            "the run's stop mark — marking the stop in ",
        ] {
            assert!(said.contains(line), "{mode}: {line}: {said}");
        }
        assert_eq!(b.index().len(), 1, "{mode}: {:?}", b.index());
        let rec = incomplete(&b);
        assert_eq!(
            (&rec["verdict"], &rec["notRun"]),
            (&json!("INCOMPLETE"), &json!([UNFINISHED, cause.note()])),
            "{mode}: {rec}"
        );
        // Recovered again, by hand: the stop's record stands, none filed beside it.
        let again = std::process::Command::new(env!("CARGO_BIN_EXE_craft"))
            .args(["audit", "recover", "--run"])
            .arg(b.path("run"))
            .env("HOME", b.path("home"))
            .output()
            .unwrap();
        let ending: Value = serde_json::from_slice(&again.stdout).unwrap();
        assert_eq!(ending["ending"], "stopped", "{mode}: {ending}");
        assert_eq!(b.index().len(), 1, "{mode}: one record of one stop");
    }
}

#[test]
fn an_audit_whose_lost_submit_filed_its_own_record_files_no_incomplete_one_beside_it() {
    // `ok`: the lens round's submit ends the pass and files its record before its save fails.
    let b = Bench::new();
    let out = lost(&b, "ok", "save");
    b.expect(&out, 1);
    let said = stdout(&out);
    assert!(
        said.contains(
            "No INCOMPLETE record of the stop was filed now: the run's own record was filed already"
        ),
        "{said}"
    );
    assert_eq!(b.index().len(), 1, "{:?}", b.index());
    assert!(incompletes(&b).is_empty(), "{:?}", incompletes(&b));
}

#[test]
fn an_audit_whose_lock_cannot_be_had_is_of_unknown_completion_and_files_nothing() {
    let b = Bench::new();
    let out = lost(&b, "ok", "lock");
    b.expect(&out, 1);
    let said = stdout(&out);
    for line in [
        "lock unavailable: taking the run's lock in ",
        "The audit's completion could not be established; no fallback record was filed",
    ] {
        assert!(said.contains(line), "{line}: {said}");
    }
    assert!(b.index().is_empty(), "{:?}", b.index());
}

#[test]
fn an_audit_resume_naming_no_directory_is_refused_as_no_run() {
    // The audit reads the run's state before its loop: a resume naming no directory is refused
    // there, nothing run, recovered or filed.
    let b = Bench::new();
    let absent = b.path("absent");
    let out = b
        .command("codex", "ok")
        .arg("--run")
        .arg(&absent)
        .output()
        .unwrap();
    b.expect(&out, 2);
    let said = stdout(&out);
    assert!(
        said.starts_with(&format!(
            "Audit refused: reading the audit state {}: ",
            absent.join("state.json").display()
        )) && said.contains(". Nothing ran."),
        "{said}"
    );
    for unsaid in [
        "Telemetry",
        "completion could not be established",
        "To resume it",
    ] {
        assert!(!said.contains(unsaid), "{unsaid}: {said}");
    }
    assert!(b.index().is_empty(), "{:?}", b.index());
    assert!(!absent.exists(), "nothing made there");
}
