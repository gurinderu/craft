//! A triage's or an audit's recovery holds the run's step lock (realm @nick/craft, node #841)
//! across its status read, its refile and its INCOMPLETE record, observed from another handle on
//! the lock's file; a lock it cannot have leaves completion unknown, nothing read or filed (#731).

use std::cell::RefCell;
use std::path::Path;

use anyhow::{Result, anyhow};
use serde_json::{Value, json};

use super::super::super::stepped_run::{Steps, ended, triage_refile};
use super::super::locked::{Watched, locked};
use super::super::review::{Unasked, nowhere};
use super::{NO_REFILE, args, steps};
use crate::unfinished::Kind;
use crate::unfinished::tests::{store_of, triage};

#[test]
fn a_run_whose_lock_cannot_be_had_is_unknown_and_nothing_is_read_or_filed() {
    let status = |_: &Path| -> Result<Value> { panic!("no status is read") };
    let k = Steps {
        hold: &|_| Err(anyhow!("another step held it for over 45s")),
        ..steps(&status, NO_REFILE)
    };
    let got = ended(&args(&nowhere(), false, Some("w")), &k, &Unasked).unwrap();
    assert_eq!(
        (&got["ending"], &got["cause"]),
        (&json!("unknown"), &json!("limit")),
        "{got}"
    );
    assert!(got["failure"].as_str().unwrap().contains("45s"), "{got}");
}

#[test]
fn the_status_and_the_refile_are_read_under_the_run_s_lock() {
    let run = tempfile::tempdir().unwrap();
    let under = RefCell::new(Vec::new());
    let status = |r: &Path| {
        under.borrow_mut().push(("status", locked(r)));
        Ok(json!({"run": r, "done": true, "planFile": "/plan", "filing": {"record": "failed"}}))
    };
    let refile = |r: &Path| {
        under.borrow_mut().push(("refile", locked(r)));
        Ok(json!({"done": true, "planFile": "/again"}))
    };
    let got = ended(
        &args(run.path(), false, None),
        &steps(&status, &refile),
        &Unasked,
    )
    .unwrap();
    assert_eq!(got["step"]["planFile"], json!("/again"), "{got}");
    assert_eq!(*under.borrow(), [("status", true), ("refile", true)]);
    assert!(!locked(run.path()), "let go once the recovery is done");
}

#[test]
fn an_unfinished_run_s_incomplete_record_is_filed_under_the_run_s_lock() {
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
    let inner = store_of(store.path());
    let w = Watched {
        run: dir.path(),
        inner: &inner,
        held: RefCell::new(Vec::new()),
    };
    let got = ended(&args(dir.path(), false, Some("weekly")), &k, &w).unwrap();
    assert_eq!(
        (&got["ending"], &got["filed"]["filed"]),
        (&json!("stopped"), &json!(true)),
        "{got}"
    );
    let held = w.held.borrow();
    assert!(
        !held.is_empty() && held.iter().all(|h| *h),
        "every write under the lock: {held:?}"
    );
}
