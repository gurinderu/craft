//! What a round's observations come to: a fallback counted per agent and noted with its first
//! failure, the lean agent's logged instead, a type retired only on the missing-type wording, and
//! nothing for a run that did not fall back.

use serde_json::json;

use super::super::memo::Memo;
use super::super::observed::Observed;
use super::{Derived, derive};

const RUST: &str = "craft:rust-reviewer";

fn round(r: u32, tasks: serde_json::Value) -> Observed {
    let mut v = json!({"round": r});
    v["tasks"] = tasks;
    serde_json::from_value(v).unwrap()
}

fn fell(id: &str, agent: &str, got: &str, said: Option<&str>) -> serde_json::Value {
    let mut named = json!({"id": id, "on": "named", "agent": agent, "got": got});
    if let Some(s) = said {
        named["said"] = json!(s);
    }
    json!([named, {"id": id, "on": "default", "agent": agent, "got": "answered"}])
}

fn tasks(parts: &[serde_json::Value]) -> serde_json::Value {
    json!(
        parts
            .iter()
            .flat_map(|p| p.as_array().unwrap().clone())
            .collect::<Vec<_>>()
    )
}

#[test]
fn a_typed_fallback_is_noted_with_its_first_failure_and_remembered() {
    let r = round(
        1,
        tasks(&[
            fell("a", RUST, "threw", Some("Error: boom\n  again")),
            fell("c", RUST, "empty", None),
        ]),
    );
    let d = derive(&[r], &Memo::default());
    assert_eq!(
        d.notes,
        [
            "round 1: 2 task(s) on `craft:rust-reviewer` ran on the default agent type instead, without its rubric (the first failed with \"Error: boom again\") — this run is weaker than a normal one, not broken."
        ]
    );
    assert_eq!(
        d.last_failure.get(RUST).map(String::as_str),
        Some("returned nothing")
    );
    assert!(
        d.retired.is_empty() && d.log.is_empty() && d.retired_log.is_empty(),
        "{d:?}"
    );
}

#[test]
fn a_round_with_no_new_failure_says_the_last_one_remembered() {
    let memo = Memo {
        last_failure: [(RUST.to_owned(), "failed with \"gone\"".to_owned())].into(),
        ..Memo::default()
    };
    let stood_in = round(
        2,
        json!([{"id": "b", "on": "default", "agent": RUST, "got": "answered"}]),
    );
    let d = derive(&[stood_in], &memo);
    assert_eq!(
        d.notes,
        [
            "round 2: 1 task(s) on `craft:rust-reviewer` ran on the default agent type instead, without its rubric (the first failed with \"gone\") — this run is weaker than a normal one, not broken."
        ]
    );
    let unknown = derive(
        &[round(
            2,
            json!([{"id": "b", "on": "default", "agent": "craft:nix-reviewer"}]),
        )],
        &memo,
    );
    assert!(
        unknown.notes[0].contains("(the agent is not registered in this session, or it failed)"),
        "{unknown:?}"
    );
}

#[test]
fn the_missing_type_wording_retires_the_agent_once_and_logs_it() {
    let missing =
        "Error: Agent type 'craft:rust-reviewer' not found. Available agents: general-purpose";
    let r = round(
        1,
        tasks(&[
            fell("a", RUST, "threw", Some(missing)),
            fell("c", RUST, "threw", Some(missing)),
        ]),
    );
    let d = derive(std::slice::from_ref(&r), &Memo::default());
    assert_eq!(d.retired, [RUST]);
    assert!(d.log.is_empty(), "{:?}", d.log);
    assert_eq!(d.retired_log.len(), 1, "{:?}", d.retired_log);
    assert!(
        d.retired_log[0]
            .starts_with("⚠️ agent 'a' as craft:rust-reviewer threw (Error: Agent type"),
        "{:?}",
        d.retired_log
    );
    let again = derive(
        &[r],
        &Memo {
            retired: vec![RUST.into()],
            ..Memo::default()
        },
    );
    assert!(
        again.retired.is_empty() && again.retired_log.is_empty(),
        "already retired: {again:?}"
    );
}

#[test]
fn a_missing_type_throw_with_nothing_in_its_place_retires_nothing() {
    // A consumer's own agent, or a run stopped on the limit: no default run followed.
    let r = round(
        1,
        json!([{"id": "x", "on": "named", "agent": "team.reviewer", "got": "threw", "said": "Agent type 'team.reviewer' not found"}]),
    );
    assert_eq!(derive(&[r], &Memo::default()), Derived::default());
    // Another task's fallback is not this one's.
    let beside = round(
        1,
        json!([
            {"id": "x", "on": "named", "agent": RUST, "got": "threw", "said": "Agent type 'craft:rust-reviewer' not found"},
            {"id": "y", "on": "named", "agent": RUST, "got": "empty"},
            {"id": "y", "on": "default", "agent": RUST, "got": "answered"},
        ]),
    );
    let d = derive(&[beside], &Memo::default());
    assert!(d.retired.is_empty(), "{d:?}");
    assert!(d.notes[0].contains("(the first returned nothing)"), "{d:?}");
}

#[test]
fn a_throw_in_other_words_or_an_empty_answer_retires_nothing() {
    let r = round(
        1,
        tasks(&[
            fell(
                "a",
                RUST,
                "threw",
                Some("subagent \"craft:rust-reviewer\" is unknown to this runtime"),
            ),
            fell("b", RUST, "empty", None),
        ]),
    );
    let d = derive(&[r], &Memo::default());
    assert!(
        d.retired.is_empty() && d.log.is_empty() && d.retired_log.is_empty(),
        "{d:?}"
    );
    assert_eq!(d.notes.len(), 1);
}

#[test]
fn a_failure_that_did_not_fall_back_is_neither_noted_nor_counted() {
    // A stop held it, or its deadline fired: no default run followed.
    let r = round(
        1,
        json!([
            {"id": "a", "on": "named", "agent": RUST, "got": "empty"},
            {"id": "b", "on": "named", "agent": RUST, "got": "deadline"},
            {"id": "c", "on": "named", "agent": RUST, "got": "answered"},
        ]),
    );
    assert_eq!(derive(&[r], &Memo::default()), Derived::default());
}

#[test]
fn the_lean_agents_fallback_is_logged_never_noted() {
    let r = round(3, tasks(&[fell("v", "craft:review-task", "empty", None)]));
    let d = derive(&[r], &Memo::default());
    assert!(d.notes.is_empty());
    assert_eq!(
        d.log,
        [
            "round 3: 1 task(s) on `craft:review-task` ran on the default agent type instead (the first returned nothing) — the same prompt, so no weaker, only costlier: each such agent also loaded the session's skill listing and project instructions."
        ]
    );
}

#[test]
fn an_unshipped_agent_is_noted_after_the_shipped_ones() {
    let r = round(
        1,
        json!([
            {"id": "x", "on": "default", "agent": "no-such-agent", "got": "answered"},
            {"id": "y", "on": "default", "agent": "no-such-agent", "got": "empty"},
            {"id": "a", "on": "named", "agent": RUST, "got": "empty"},
            {"id": "a", "on": "default", "agent": RUST, "got": "skipped"},
        ]),
    );
    let d = derive(&[r], &Memo::default());
    assert_eq!(d.notes.len(), 2, "{d:?}");
    assert!(
        d.notes[0].starts_with("round 1: 1 task(s) on `craft:rust-reviewer`"),
        "{d:?}"
    );
    assert_eq!(
        d.notes[1],
        "round 1: 2 task(s) named `no-such-agent`, which this plugin does not ship, and ran on the default agent type — this run is weaker than a normal one, not broken."
    );
}

#[test]
fn a_task_put_on_the_default_by_its_plan_is_no_fallback() {
    let r = round(
        1,
        json!([{"id": "r", "on": "default", "got": "empty"}, {"id": "s", "on": "default", "got": "threw", "said": "x"}]),
    );
    assert_eq!(derive(&[r], &Memo::default()), Derived::default());
}

#[test]
fn each_round_is_noted_under_its_own_number() {
    let one = round(1, tasks(&[fell("a", RUST, "empty", None)]));
    let two = round(2, tasks(&[fell("b", RUST, "threw", Some("late"))]));
    let d = derive(&[one, two], &Memo::default());
    assert_eq!(d.notes.len(), 2);
    assert!(
        d.notes[0].starts_with("round 1: 1 task(s)")
            && d.notes[0].contains("(the first returned nothing)")
    );
    assert!(
        d.notes[1].starts_with("round 2: 1 task(s)")
            && d.notes[1].contains("(the first failed with \"late\")")
    );
    assert_eq!(
        d.last_failure.get(RUST).map(String::as_str),
        Some("failed with \"late\"")
    );
}

#[test]
fn an_agents_failures_only_its_first_last_and_first_missing_type_change_what_derives() {
    // The driver sends only these (integrations/shared/cli-step-noted.mjs, `observedArg`): what
    // the others said must not change a note, a log line, a retirement or the last failure.
    const NIX: &str = "craft:nix-reviewer";
    let missing = "Error: Agent type 'craft:rust-reviewer' not found";
    let whole = [
        fell("a", RUST, "threw", Some("Error: overloaded")),
        fell("b", RUST, "threw", Some("Error: busy")),
        fell("c", RUST, "threw", Some(missing)),
        fell("d", RUST, "empty", None),
        fell("e", RUST, "threw", Some(missing)),
        fell("f", RUST, "threw", Some("Error: rate limited")),
        fell("x", NIX, "empty", None),
    ];
    let named_dropped = |id: &str| {
        let mut p = whole
            .iter()
            .find(|p| p[0]["id"] == id)
            .unwrap()
            .as_array()
            .unwrap()
            .clone();
        p.remove(0);
        serde_json::Value::Array(p)
    };
    let sent: Vec<_> = whole
        .iter()
        .map(|p| match p[0]["id"].as_str().unwrap() {
            id @ ("b" | "d" | "e") => named_dropped(id),
            _ => p.clone(),
        })
        .collect();
    let memo = Memo::default();
    let full = derive(&[round(2, tasks(&whole))], &memo);
    let pruned = derive(&[round(2, tasks(&sent))], &memo);
    assert_eq!(full, pruned);
    assert_eq!(full.retired, [RUST]);
    assert_eq!(full.notes.len(), 2, "{:?}", full.notes);
}
