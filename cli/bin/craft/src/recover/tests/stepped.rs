//! A triage's or an audit's lost step recovered from its status: a held stop and a finished run end
//! as the binary left them, the record filed again only when the kind's `--resume` would file it;
//! an unfinished run stops where it stands, filed INCOMPLETE once for its stop — a start cut short
//! during its gate for a lost step whatever the driver saw —; a status that cannot be read leaves
//! completion unknown and files nothing.

use std::cell::Cell;
use std::path::Path;

use anyhow::{Result, anyhow};
use serde_json::{Value, json};

use super::super::RecoverArgs;
use super::super::stepped_run::{Steps, ended};
use super::review::Unasked;
use crate::unfinished::Kind;

fn args(run: &Path, harness: bool, limit: Option<&str>) -> RecoverArgs {
    RecoverArgs {
        run: run.to_path_buf(),
        harness,
        limit: limit.map(str::to_owned),
        output_tokens: Some(40),
    }
}

fn steps<'a>(
    status: &'a dyn Fn(&Path) -> Result<Value>,
    refile: &'a dyn Fn(&Path) -> Result<Value>,
) -> Steps<'a> {
    Steps {
        kind: Kind::Triage,
        status,
        refiles: crate::run::unfiled,
        refile,
        hold: &|run| Ok(craft_step::claude::lock::hold(run)?),
    }
}

const NO_REFILE: &dyn Fn(&Path) -> Result<Value> = &|_| panic!("no refile is asked");

#[test]
fn a_held_stop_ends_as_the_binary_holds_it() {
    let status = |_: &Path| {
        Ok(
            json!({"run": "/r", "done": false, "stopped": {"cause": "limit"}, "filing": {"record": "failed"}}),
        )
    };
    let got = ended(
        &args(Path::new("/r"), false, None),
        &steps(&status, NO_REFILE),
        &Unasked,
    )
    .unwrap();
    assert_eq!(got["ending"], json!("finished"), "{got}");
    assert_eq!(got["step"]["stopped"]["cause"], json!("limit"));
}

#[test]
fn a_finished_run_is_refiled_only_when_its_record_did_not_land() {
    let asked = Cell::new(0);
    let refile = |_: &Path| {
        asked.set(asked.get() + 1);
        Ok(json!({"done": true, "planFile": "/again"}))
    };
    for (record, plan) in [("filed", "/plan"), ("failed", "/again")] {
        let status = move |_: &Path| {
            Ok(
                json!({"run": "/r", "done": true, "planFile": "/plan", "filing": {"record": record}}),
            )
        };
        let got = ended(
            &args(Path::new("/r"), false, None),
            &steps(&status, &refile),
            &Unasked,
        )
        .unwrap();
        assert_eq!(got["step"]["planFile"], json!(plan), "{got}");
    }
    assert_eq!(asked.get(), 1);
}

/// What `recover` prints of a finished triage whose record did not land, refiled through `refile`.
fn refiled(refile: &dyn Fn(&Path) -> Result<Value>) -> Value {
    let status = |_: &Path| {
        Ok(json!({"run": "/r", "done": true, "planFile": "/plan", "filing": {"record": "failed"}}))
    };
    ended(
        &args(Path::new("/r"), false, None),
        &steps(&status, refile),
        &Unasked,
    )
    .unwrap()
}

#[test]
fn a_refile_is_read_as_the_host_driver_reads_it() {
    // One that hands out work leaves the run unrecorded, nothing filed.
    let got = refiled(&|_| Ok(json!({"done": false, "tasks": []})));
    assert_eq!(
        (&got["ending"], &got["report"]),
        (&json!("unrecorded"), &json!("/plan")),
        "{got}"
    );
    assert!(
        got["why"].as_str().unwrap().contains("handed out new work"),
        "{got}"
    );
    // One that holds the run stopped ends on that stop.
    let got = refiled(&|_| Ok(json!({"done": false, "stopped": {"cause": "limit"}})));
    assert_eq!(
        (&got["ending"], &got["step"]["stopped"]["cause"]),
        (&json!("finished"), &json!("limit")),
        "{got}"
    );
    // One that failed is said in the status's telemetry.
    let got = refiled(&|_| Err(anyhow!("the store is down")));
    assert_eq!(
        (&got["ending"], &got["step"]["filing"]["lost"]),
        (
            &json!("finished"),
            &json!(["the record's refiling — the store is down"])
        ),
        "{got}"
    );
}

#[test]
fn a_run_whose_lock_cannot_be_had_is_unknown_and_nothing_is_read_or_filed() {
    let status = |_: &Path| -> Result<Value> { panic!("no status is read") };
    let k = Steps {
        hold: &|_| Err(anyhow!("another step held it for over 45s")),
        ..steps(&status, NO_REFILE)
    };
    let got = ended(&args(Path::new("/r"), false, Some("w")), &k, &Unasked).unwrap();
    assert_eq!(
        (&got["ending"], &got["cause"]),
        (&json!("unknown"), &json!("limit")),
        "{got}"
    );
    assert!(got["failure"].as_str().unwrap().contains("45s"), "{got}");
}

#[test]
fn an_audit_that_leaves_work_is_never_refiled() {
    let status = |_: &Path| {
        Ok(
            json!({"run": "/r", "done": true, "verdict": "Approve", "unread": {"count": 1}, "filing": {"record": "failed"}}),
        )
    };
    let k = Steps {
        kind: Kind::Audit,
        refiles: crate::run::audit::refiles,
        ..steps(&status, NO_REFILE)
    };
    let got = ended(&args(Path::new("/r"), false, None), &k, &Unasked).unwrap();
    assert_eq!(got["ending"], json!("finished"), "{got}");
}

#[test]
fn a_status_that_cannot_be_read_leaves_completion_unknown_and_files_nothing() {
    let status = |_: &Path| Err(anyhow!("reading the run state: gone"));
    let got = ended(
        &args(Path::new("/r"), true, None),
        &steps(&status, NO_REFILE),
        &Unasked,
    )
    .unwrap();
    assert_eq!(
        (&got["ending"], &got["cause"]),
        (&json!("unknown"), &json!("harness")),
        "{got}"
    );
    assert!(got["failure"].as_str().unwrap().contains("gone"), "{got}");
}

#[test]
fn a_start_cut_during_its_gate_stops_on_a_lost_step_whatever_the_driver_saw() {
    let status =
        |_: &Path| Ok(json!({"run": "/r", "done": false, "phase": "lens", "gateCut": true}));
    let got = ended(
        &args(Path::new("/r"), true, Some("w")),
        &steps(&status, NO_REFILE),
        &Unasked,
    );
    let got = got.unwrap();
    assert_eq!(
        (
            &got["ending"],
            &got["cause"],
            &got["gateCut"],
            &got["phase"]
        ),
        (
            &json!("stopped"),
            &json!("step"),
            &json!(true),
            &json!("lens")
        ),
        "{got}"
    );
}

mod filed;
