//! A triage's finished run whose record did not land, refiled: the refile is read as the host
//! driver reads it — one that hands out work leaves the run unrecorded, one that holds it stopped
//! ends on that stop, one that failed is said in the status's telemetry.

use std::path::Path;

use anyhow::{Result, anyhow};
use serde_json::{Value, json};

use super::super::super::stepped_run::ended;
use super::super::review::{Unasked, nowhere};
use super::{args, steps};

/// What `recover` prints of a finished triage whose record did not land, refiled through `refile`.
fn refiled(refile: &dyn Fn(&Path) -> Result<Value>) -> Value {
    let status = |_: &Path| {
        Ok(json!({"run": "/r", "done": true, "planFile": "/plan", "filing": {"record": "failed"}}))
    };
    ended(
        &args(&nowhere(), false, None),
        &steps(&status, refile),
        &Unasked,
        None,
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
    // The Workflow's answer says it too, worded after the refile failed.
    let answer = got["step"]["answer"].as_str().unwrap_or_default();
    assert!(
        answer.contains("## ⚠️ Telemetry lost")
            && answer.contains("the record's refiling — the store is down"),
        "{got}"
    );
}
