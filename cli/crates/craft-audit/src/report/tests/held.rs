//! A gate left unknown holds an Approve at Warning, as the review's does (realm @nick/craft, node
//! #487): it never lowers a Block or a Warning a confirmed finding gives, and beside a pass that left
//! work it reads `Warning (INCOMPLETE)`.

use craft_review::gate::{Gate, Status, Track};

use super::{settled, state};
use crate::report::{summary, verdict};
use crate::scout::profiles;

#[test]
fn an_unknown_gate_holds_approve_at_warning_and_lowers_no_worse_verdict() {
    let v = |f: &[serde_json::Value], inc| verdict(f, inc, true);
    assert_eq!(v(&[], false), "Warning");
    assert_eq!(v(&[settled("Low", "confirmed")], false), "Warning");
    assert_eq!(v(&[settled("Medium", "confirmed")], false), "Warning");
    assert_eq!(v(&[settled("High", "confirmed")], false), "Block");
    assert_eq!(v(&[settled("Critical", "confirmed")], false), "Block");
    assert_eq!(v(&[settled("High", "suspected")], false), "Warning");
}

#[test]
fn an_unknown_gate_beside_work_left_reads_warning_incomplete_and_a_block_stays_block() {
    let v = |f: &[serde_json::Value], inc| verdict(f, inc, true);
    assert_eq!(v(&[], true), "Warning (INCOMPLETE)");
    assert_eq!(
        v(&[settled("High", "confirmed")], true),
        "Block (INCOMPLETE)"
    );
    assert_eq!(verdict(&[], true, false), "INCOMPLETE");
}

#[test]
fn a_summary_over_an_unknown_gate_holds_its_verdict_and_one_that_passed_does_not() {
    let mut s = state(&["a.rs"]);
    let track = |status| Track {
        profile: "rust".into(),
        status,
        ..Track::default()
    };
    s.gate = Gate {
        tracks: vec![track(Status::Unknown)],
        ..Gate::default()
    };
    let sum = summary(&s, &profiles().unwrap());
    assert_eq!(
        sum.verdict, "Warning (INCOMPLETE)",
        "nothing was read: {sum:?}"
    );
    assert!(
        sum.gate
            .line
            .as_deref()
            .is_some_and(|l| l.starts_with("⚠️ At most Warning"))
    );
    assert!(!sum.gate.red());
    for status in [Status::Pass, Status::Nothing] {
        s.gate.tracks = vec![track(status)];
        let sum = summary(&s, &profiles().unwrap());
        assert_eq!((sum.verdict.as_str(), sum.gate.line), ("INCOMPLETE", None));
    }
}

#[test]
fn a_red_gate_over_a_scope_no_lens_reads_is_block_not_nothing_to_audit() {
    // No profile took a file a lens reads: no job, so nothing a red gate kept from running.
    let mut s = state(&[]);
    s.gate = Gate {
        tracks: vec![Track {
            profile: "nix".into(),
            status: Status::Fail,
            ..Track::default()
        }],
        ..Gate::default()
    };
    let sum = summary(&s, &profiles().unwrap());
    assert!(sum.gate.not_run.is_empty(), "{sum:?}");
    assert!(sum.gate.red(), "{sum:?}");
    assert_eq!(sum.verdict, "Block", "{sum:?}");
}
