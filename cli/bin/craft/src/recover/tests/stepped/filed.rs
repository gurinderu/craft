//! A triage the binary did not finish, recovered from its real status: filed INCOMPLETE once for
//! its stop however often recovered, the cause the driver's.

use craft_review::filing::{StopCause, UNFINISHED};
use serde_json::json;

use super::super::super::stepped_run::{Steps, ended, triage_refile};
use super::args;
use crate::unfinished::Kind;
use crate::unfinished::tests::{rows, store_of, triage};

#[test]
fn an_unfinished_triage_is_filed_once_for_its_stop() {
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
    let k = Steps {
        kind: Kind::Triage,
        status: &crate::triage::status,
        refiles: crate::run::unfiled,
        refile: &triage_refile,
        hold: &|run| Ok(craft_step::claude::lock::hold(run)?),
    };
    let w = store_of(store.path());
    let a = args(dir.path(), false, Some("weekly"));
    let first = ended(&a, &k, &w, None).unwrap();
    assert_eq!(
        (&first["ending"], &first["cause"], &first["filed"]["filed"]),
        (&json!("stopped"), &json!("limit"), &json!(true)),
        "{first}"
    );
    assert!(!first["phase"].as_str().unwrap().is_empty(), "{first}");
    let again = ended(&a, &k, &w, None).unwrap();
    assert_eq!(again["filed"]["file"], first["filed"]["file"], "{again}");
    let rec = &rows(store.path())[0];
    assert_eq!(rec["verdict"], json!("INCOMPLETE"), "{rec}");
    let file = first["filed"]["file"].as_str().unwrap();
    let stored: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    assert_eq!(
        stored["notRun"],
        json!([UNFINISHED, StopCause::Limit.note()]),
        "the record's stop line is the cause the driver saw: {stored}"
    );
    assert_eq!(rows(store.path()).len(), 1);
}

#[test]
fn a_triage_recovered_stopped_takes_no_plain_submit_and_goes_on_by_resume() {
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
    let k = Steps {
        kind: Kind::Triage,
        status: &crate::triage::status,
        refiles: crate::run::unfiled,
        refile: &triage_refile,
        hold: &|run| Ok(craft_step::claude::lock::hold(run)?),
    };
    let got = ended(
        &args(dir.path(), false, None),
        &k,
        &store_of(store.path()),
        None,
    )
    .unwrap();
    assert_eq!(got["filed"]["filed"], json!(true), "{got}");
    let submit = |resume| {
        crate::triage::submit_observed(&crate::triage::SubmitArgs {
            run: dir.path().to_path_buf(),
            answers: None,
            degraded: Vec::new(),
            limit: None,
            resume,
            abandoned: Vec::new(),
            host_errors: Vec::new(),
            observed: None,
        })
    };
    let refused = format!("{:#}", submit(false).unwrap_err());
    assert!(
        refused.contains("a recovery marked the run in "),
        "{refused}"
    );
    assert!(refused.contains("craft triage submit --run '"), "{refused}");
    assert_eq!(
        rows(store.path()).len(),
        1,
        "the refused submit filed nothing"
    );
    let state = std::fs::read(dir.path().join("state.json")).unwrap();
    let resumed = submit(true);
    let said = resumed
        .as_ref()
        .map_or_else(|e| format!("{e:#}"), ToString::to_string);
    assert!(!said.contains("a recovery marked the run in "), "{said}");
    assert!(resumed.is_ok(), "the resume goes on as before: {said}");
    assert_ne!(
        std::fs::read(dir.path().join("state.json")).unwrap(),
        state,
        "and steps the run: {said}"
    );
    submit(false).expect("a plain submit after the resume goes on");
}

#[test]
fn a_triage_a_driver_of_the_binary_s_own_moved_on_is_no_longer_marked() {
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
    let k = Steps {
        kind: Kind::Triage,
        status: &crate::triage::status,
        refiles: crate::run::unfiled,
        refile: &triage_refile,
        hold: &|run| Ok(craft_step::claude::lock::hold(run)?),
    };
    ended(
        &args(dir.path(), false, None),
        &k,
        &store_of(store.path()),
        None,
    )
    .unwrap();
    assert!(craft_step::recovered::marked(dir.path()));
    let a = |resume| crate::triage::SubmitArgs {
        run: dir.path().to_path_buf(),
        answers: None,
        degraded: Vec::new(),
        limit: None,
        resume,
        abandoned: Vec::new(),
        host_errors: Vec::new(),
        observed: None,
    };
    // `craft triage run`'s own step, which reads no mark: its save clears it.
    crate::triage::submit(&a(false)).unwrap();
    assert!(!craft_step::recovered::marked(dir.path()));
    crate::triage::submit_observed(&a(false)).expect("the run moved past its stop");
}
