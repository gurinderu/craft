//! The ending a recovery prints, read for the loop, and the endings the loop's stand-in binaries
//! print in its place.

use std::path::Path;

use serde_json::{Value, json};

use super::{Recovered, Seen, read};
use crate::run::refiled::Refiled;

/// A run the binary ended with `step`.
pub(crate) fn finished(step: &Value) -> Value {
    json!({"ending": "finished", "step": step})
}

/// A run the binary finished whose record could not be filed: its verdict and report, and why.
pub(crate) fn unrecorded(verdict: &str, report: &str, why: &str) -> Value {
    json!({"ending": "unrecorded", "verdict": verdict, "report": report, "why": why})
}

/// A run the recovery stopped where it stood, `filed` saying what its stop's filing did.
pub(crate) fn stopped(run: &Path, standing: &str, phase: &str, filed: &Value) -> Value {
    json!({"run": run, "ending": "stopped", "cause": "step", "standing": standing,
        "phase": phase, "gateCut": false, "filed": filed})
}

/// A run whose completion is unknown, its status not read for `failure`.
pub(crate) fn unknown(failure: &str) -> Value {
    json!({"ending": "unknown", "cause": "step", "failed": "status", "failure": failure})
}

#[test]
fn each_ending_is_read_as_the_recovery_printed_it() {
    let step = json!({"done": true, "verdict": "Approve"});
    assert_eq!(read(&finished(&step)), Recovered::Finished(step));
    assert_eq!(
        read(&unrecorded("Block", "/r.md", "handed out work")),
        Recovered::Unrecorded {
            verdict: "Block".into(),
            report: "/r.md".into(),
            why: "handed out work".into()
        }
    );
    let filed = json!({"filed": false, "lost": ["the run record — down"]});
    assert_eq!(
        read(&stopped(Path::new("/r"), "round 2", "lens", &filed)),
        Recovered::Stopped {
            standing: "round 2".into(),
            phase: "lens".into(),
            gate_cut: false,
            filed: Refiled {
                line: crate::run::refiled::NOT_LANDED.into(),
                lost: vec!["the run record — down".into()],
                unlinked: None,
            },
        }
    );
    assert_eq!(
        read(&unknown("reading the run state: gone")),
        Recovered::Unknown("status unavailable: reading the run state: gone".into())
    );
    let lock = json!({"ending": "unknown", "cause": "step", "failed": "lock",
        "failure": "taking the run's lock: timed out"});
    assert_eq!(
        read(&lock),
        Recovered::Unknown("lock unavailable: taking the run's lock: timed out".into())
    );
}

#[test]
fn an_ending_this_driver_does_not_know_leaves_completion_unknown() {
    for ending in [json!({"ending": "unread", "brief": {}}), json!({})] {
        let Recovered::Unknown(why) = read(&ending) else {
            panic!("{ending}");
        };
        assert!(why.contains("an ending this driver does not know"), "{why}");
    }
}

#[test]
fn a_recovery_is_told_the_limit_the_loop_saw_and_nothing_a_harness_did() {
    let seen = Seen {
        limit: Some("weekly"),
        agents: 3,
    };
    let told = seen.told(Path::new("/r"));
    assert_eq!(
        (told.run.as_path(), told.harness, told.limit.as_deref()),
        (Path::new("/r"), false, Some("weekly"))
    );
    assert_eq!(told.output_tokens, None);
}
