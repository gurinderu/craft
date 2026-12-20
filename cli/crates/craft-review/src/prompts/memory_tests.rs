//! A lens prompt carries the memory's records of its slice, and a lens handed them answers with
//! its set-asides (realm @nick/craft, node #874).

use serde_json::Value;

use super::{LensIn, PromptContext, lens_prompt};
use crate::memory::{History, RecordKind, Slot, SlotRecord};
use crate::plan::Plan;
use crate::profile::Profile;
use crate::rounds::answer_schema;

fn plan() -> Plan {
    serde_json::from_value(serde_json::json!({
        "sizeBucket": "medium", "lenses": ["errors"], "maxRounds": 1, "verifyVotes": 1,
        "isLibrary": false, "securitySensitive": false, "intent": "", "spec": "", "churn": [],
        "repoRules": [], "surfaceDropped": [], "lightSkipped": []
    }))
    .unwrap()
}

fn render(ctx: &PromptContext, pathspec: &str) -> String {
    let (rust, plan) = (Profile::load("rust").unwrap(), plan());
    let at = LensIn {
        profile: &rust,
        lens: "errors",
        plan: &plan,
        pathspec,
        prior: "none yet",
    };
    lens_prompt(ctx, &at).unwrap()
}

#[test]
fn a_lens_prompt_carries_the_records_of_its_slice_after_what_was_already_found() {
    let record = SlotRecord {
        id: "decision-7".into(),
        kind: RecordKind::Decision,
        title: "f returns 1".into(),
        reason: "1 is intended".into(),
        scope: "src/lib.rs".into(),
        files: vec!["src/lib.rs".into()],
        history: History {
            known: true,
            line: "History: PR #5 merged 2026-05-02, in no tag; scope unchanged since the merge"
                .into(),
        },
        ..SlotRecord::default()
    };
    let ctx = PromptContext {
        memory: Slot {
            records: vec![record],
        },
        ..PromptContext::fixture("/work/repo", "origin/main")
    };
    let p = render(&ctx, "'*.rs'");
    let memory = p.find("\nPROJECT MEMORY: ").expect(&p);
    assert!(p.find("ALREADY-FOUND").is_some_and(|a| a < memory), "{p}");
    assert!(p.contains("BEGIN RECORD decision-7 (decision)\n  scope: `src/lib.rs`\n  claim: f returns 1 — 1 is intended"), "{p}");
    assert!(
        p.contains("  History: PR #5 merged 2026-05-02, in no tag"),
        "{p}"
    );
    assert!(
        p.contains("Return {lens, rubricRead[], findings[], setAside[]};"),
        "{p}"
    );
    assert!(!render(&ctx, "'*.nix'").contains("PROJECT MEMORY"));
}

fn required(v: &Value) -> Vec<&str> {
    v["required"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect()
}

#[test]
fn a_judging_lens_must_say_what_it_set_aside_and_the_negative_space_lens_need_not() {
    let rust = Profile::load("rust").unwrap();
    assert_eq!(
        required(&answer_schema(&rust, "errors", false).unwrap()),
        ["lens", "findings", "setAside"]
    );
    let units = answer_schema(&rust, "errors", true).unwrap();
    assert!(required(&units).contains(&"setAside"));
    let item = &units["properties"]["setAside"]["items"];
    // A set-aside names the harm it claims, so the engine judges it as verification would.
    let finding = required(&item["properties"]["finding"]);
    assert!(finding.ends_with(&["harm", "harmLevel"]), "{finding:?}");
    assert_eq!(
        required(item),
        [
            "record",
            "finding",
            "groundCheckedAt",
            "groundHolds",
            "intent"
        ]
    );
    let negative = answer_schema(&rust, "negative-space", false).unwrap();
    assert_eq!(required(&negative), ["lens", "findings"]);
    assert!(negative["properties"].get("setAside").is_some());
    let finding = &negative["properties"]["findings"]["items"]["properties"];
    assert_eq!(required(&finding["againstRecord"]), ["record", "why"]);
    // The audit shares the file and is asked for none (node #874 binds the review's lenses).
    assert_eq!(
        required(&crate::content::schema("findings").unwrap()),
        ["lens", "findings"]
    );
}
