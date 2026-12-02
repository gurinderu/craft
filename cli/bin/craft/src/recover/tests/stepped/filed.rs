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
    let first = ended(&a, &k, &w).unwrap();
    assert_eq!(
        (&first["ending"], &first["cause"], &first["filed"]["filed"]),
        (&json!("stopped"), &json!("limit"), &json!(true)),
        "{first}"
    );
    assert!(!first["phase"].as_str().unwrap().is_empty(), "{first}");
    let again = ended(&a, &k, &w).unwrap();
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
