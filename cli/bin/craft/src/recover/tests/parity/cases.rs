//! The cases of `content/parity/recover-endings.json`, each recovered in a directory of its own
//! that holds no run.

use std::cell::RefCell;
use std::path::Path;

use anyhow::{Result, anyhow};
use serde_json::{Value, json};

use super::super::super::RecoverArgs;
use super::super::super::reviewed::ended as reviewed;
use super::super::super::stepped_run::{Steps, ended as stepped};
use super::super::review::{Fake, Unasked, args, status};
use super::host_free;
use crate::unfinished::Kind;

/// `printed` as the file holds it: its run `named`, any OS error said alike.
fn held(printed: &Value, run: &Path, named: &str) -> Value {
    serde_json::from_str(&host_free(&printed.to_string(), run, named)).expect("JSON")
}

fn review(name: &str, f: &Fake, brief: bool) -> Value {
    let dir = tempfile::tempdir().unwrap();
    let mut a = args(false, Some("weekly"), brief);
    a.lost.run = dir.path().to_path_buf();
    let printed = reviewed(&a, f, &Unasked, None).unwrap();
    json!({"name": name, "kind": "review", "printed": held(&printed, dir.path(), "/tmp/run-r")})
}

fn triage(name: &str, said: Result<Value>, refile: Result<Value>) -> Value {
    triage_seen(name, (true, None), said, refile)
}

/// [`triage`] whose driver saw the lost step as `seen`: the harness refused it, and the limit it saw.
fn triage_seen(
    name: &str,
    (harness, limit): (bool, Option<&str>),
    said: Result<Value>,
    refile: Result<Value>,
) -> Value {
    let dir = tempfile::tempdir().unwrap();
    let (said, refile) = (RefCell::new(Some(said)), RefCell::new(Some(refile)));
    let status = |_: &Path| said.borrow_mut().take().expect("asked once");
    let again = |_: &Path| refile.borrow_mut().take().expect("asked once");
    let k = Steps {
        kind: Kind::Triage,
        status: &status,
        refiles: crate::run::unfiled,
        refile: &again,
        hold: &|run| Ok(craft_step::claude::lock::hold(run)?),
    };
    let a = RecoverArgs {
        run: dir.path().to_path_buf(),
        harness,
        limit: limit.map(str::to_owned),
        output_tokens: None,
    };
    let printed = stepped(&a, &k, &Unasked, None).unwrap();
    json!({"name": name, "kind": "triage", "printed": held(&printed, dir.path(), "/tmp/run-t")})
}

/// A triage whose run's lock another process holds past the wait: no ending is printed, but the
/// busy line a step prints, and the command exits [`crate::run::BUSY_EXIT`].
fn busy(name: &str) -> Value {
    let dir = tempfile::tempdir().unwrap();
    let status = |_: &Path| -> Result<Value> { Err(anyhow!("not asked")) };
    let k = Steps {
        kind: Kind::Triage,
        status: &status,
        refiles: crate::run::unfiled,
        refile: &status,
        hold: &|run| {
            Err(crate::run::not_held(
                run,
                craft_step::handoff::HandoffError::Busy {
                    path: craft_step::claude::lock::file(run),
                    source: std::io::Error::other("another step held it for over 45s"),
                },
            ))
        },
    };
    let a = RecoverArgs {
        run: dir.path().to_path_buf(),
        harness: false,
        limit: None,
        output_tokens: None,
    };
    let e = stepped(&a, &k, &Unasked, None).expect_err("busy");
    let printed = crate::run::busy_printed(&e).expect("the busy line");
    json!({"name": name, "kind": "triage", "exit": crate::run::BUSY_EXIT,
        "printed": held(&printed, dir.path(), "/tmp/run-t")})
}

fn finished(record: &str) -> Value {
    json!({"run": "/tmp/run-r", "done": true, "verdict": "Block", "line": "Block — 1 High",
        "report": "/tmp/run-r/report.md", "findings": [], "filing": {"record": record, "lost": []}})
}

/// A brief status of a run the binary ended, its telemetry's lost writes `lost` and `pending`
/// stopped parts' records waiting.
fn brief(lost: &[&str], pending: u64) -> Value {
    json!({"run": "/tmp/run-r", "brief": true, "phase": "done", "round": 1, "done": true,
        "stopped": false, "verdict": "Block", "line": "Block — 1 High", "report": "/tmp/run-r/report.md",
        "filing": {"record": "filed", "kept": true, "pending": pending, "lost": lost}})
}

/// A review held on the usage limit, as its brief status says it: its stop step kept, no verdict.
fn held_brief(lost: &[&str], pending: u64) -> Value {
    held_on("weekly", lost, pending)
}

/// [`held_brief`] on the limit `text` — the pace's give-up on the request rate names itself.
fn held_on(text: &str, lost: &[&str], pending: u64) -> Value {
    json!({"run": "/tmp/run-r", "brief": true, "phase": "lenses", "round": 2, "done": false,
        "stopped": true, "stop": {"cause": "limit", "text": text},
        "filing": {"record": "filed", "kept": true, "pending": pending, "lost": lost}})
}

/// The pace's give-up on the request rate, as the native drivers hand it on (realm @nick/craft,
/// node #921).
fn rate() -> String {
    format!(
        "{}: ERROR: exceeded retry limit, last status: 429 Too Many Requests",
        craft_step::stop::RATE_GIVE_UP
    )
}

fn briefly(name: &str, b: Value) -> Value {
    let f = Fake {
        briefs: vec![b].into(),
        ..Fake::default()
    };
    review(name, &f, true)
}

fn fully(name: &str, s: Value) -> Value {
    let f = Fake {
        status: Some(s),
        ..Fake::default()
    };
    review(name, &f, false)
}

pub(super) fn cases() -> Vec<Value> {
    let refile_failed = Fake {
        status: Some(status(true, "failed", Some(&finished("failed")))),
        ..Fake::default()
    };
    let lost = ["the run directory (the record itself landed) — disk full"];
    let triage_done = craft_triage::step::with_answer(
        json!({"run": "/tmp/run-t", "done": true, "planFile": "/tmp/run-t/plan.json", "filing": {"record": "failed"}}),
    );
    vec![
        fully(
            "a review the binary finished",
            status(true, "filed", Some(&finished("filed"))),
        ),
        review("a review whose refile failed", &refile_failed, false),
        briefly("a review read in brief", brief(&[], 0)),
        briefly(
            "a review read in brief whose writes did not all land",
            brief(&lost, 1),
        ),
        briefly("a review held stopped, read in brief", held_brief(&[], 0)),
        briefly(
            "a review held stopped whose writes did not all land, read in brief",
            held_brief(&lost, 1),
        ),
        briefly(
            "a review held stopped on the request rate, read in brief",
            held_on(&rate(), &[], 0),
        ),
        fully(
            "a review finished with no step kept",
            status(true, "none", None),
        ),
        fully(
            "a review the binary did not finish",
            status(false, "none", None),
        ),
        review(
            "a review whose status cannot be read",
            &Fake::default(),
            false,
        ),
        triage(
            "a triage the binary finished",
            Ok(triage_done.clone()),
            // As the binary prints it: with the Workflow's answer.
            Ok(craft_triage::step::with_answer(
                json!({"run": "/tmp/run-t", "done": true, "planFile": "/tmp/run-t/plan.json", "filing": {"record": "filed"}}),
            )),
        ),
        triage(
            "a triage whose refile handed out work",
            Ok(triage_done),
            Ok(json!({"run": "/tmp/run-t", "done": false, "tasks": []})),
        ),
        triage(
            "a triage whose start a stop cut during its gate",
            Ok(json!({"run": "/tmp/run-t", "done": false, "phase": "validate", "gateCut": true})),
            Err(anyhow!("not asked")),
        ),
        triage_seen(
            "a triage the binary did not finish after the pace gave up on the request rate",
            (false, Some(&rate())),
            Ok(json!({"run": "/tmp/run-t", "done": false, "phase": "validate"})),
            Err(anyhow!("not asked")),
        ),
        triage_seen(
            "a triage held stopped on the request rate",
            (false, Some(&rate())),
            Ok(craft_triage::step::with_answer(
                json!({"run": "/tmp/run-t", "done": false, "phase": "validate", "stopped": {"cause": "limit", "text": rate()}}),
            )),
            Err(anyhow!("not asked")),
        ),
        triage(
            "a triage whose status cannot be read",
            Err(anyhow!("reading the run state: gone")),
            Err(anyhow!("not asked")),
        ),
        busy("a triage whose run another process holds past the wait"),
    ]
}
