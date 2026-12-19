//! Where the lines a finished run publishes on start: a delta's synthetic base, else the base as
//! given (realm @nick/craft, node #923).

use serde_json::{Value, json};

use super::{base, since};
use crate::git::Since;
use crate::state::{RunState, STATE_VERSION};

const S: &str = "5555555555555555555555555555555555555555";

fn run(across: &Value, chain: &Value) -> RunState {
    let mut diff = json!({"base": "given", "mergeBase": "abc", "head": "h", "dirty": false, "files": [], "stat": "", "log": ""});
    if !across.is_null() {
        diff["across"] = across.clone();
    }
    serde_json::from_value(json!({
        "version": STATE_VERSION,
        "context": {"repo": "/r", "base": "given", "spec": "", "craftRoot": null, "craftVersion": null},
        "diff": diff, "chain": chain,
        "tracks": [], "light": false, "phase": "done", "tasks": [], "verdict": "Warning",
        "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
        "findings": [], "settled": [], "notes": [], "notRun": []
    }))
    .unwrap()
}

#[test]
fn a_delta_read_across_a_merge_publishes_from_its_synthetic_base() {
    let r = run(
        &json!({"merge": "m", "parent": "p", "synthetic": S}),
        // As a run starts it: its chain's base is the base given, the delta's own.
        &json!({"base": "given"}),
    );
    assert_eq!(since(&r), Since::Commit(S));
}

#[test]
fn a_chained_round_and_a_run_read_whole_publish_from_the_base_as_given() {
    let across = json!({"merge": "m", "parent": "p", "synthetic": S});
    let chained = run(&across, &json!({"base": "origin/main"}));
    assert_eq!(since(&chained), Since::MergeBase("origin/main"));
    let whole = run(&Value::Null, &json!({"base": "given"}));
    assert_eq!(since(&whole), Since::MergeBase("given"));
    let fell = run(
        &json!({"merge": "m", "parent": "p", "fallback": "old"}),
        &json!({"base": "given"}),
    );
    assert_eq!(since(&fell), Since::MergeBase("given"));
}

#[test]
fn a_widened_delta_whose_chain_base_tracks_its_diff_base_publishes_the_widened_range() {
    let mut widened = run(
        &json!({"merge": "m", "parent": "p", "synthetic": S}),
        &json!({"base": "earlier"}),
    );
    widened.diff.base = "earlier".into();
    assert_eq!(base(&widened), "earlier");
    assert_eq!(since(&widened), Since::Commit(S));

    widened.diff.across = None;
    assert_eq!(base(&widened), "earlier");
    assert_eq!(since(&widened), Since::MergeBase("earlier"));
}
