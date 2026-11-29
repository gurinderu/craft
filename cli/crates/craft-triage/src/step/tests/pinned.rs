//! A recall that could not reach the pinned backend — OpenCode's read-only agent has no MCP
//! tools — leaves a plan whose memory is not read and degraded, never a clean "memory: none".

use craft_store::js::Js;
use serde_json::{Value, json};

use super::{Unused, case, plan_of, run_given};

/// The "memory degraded" case, its recall answering as an agent that could not reach the store.
fn unreachable() -> Js {
    let mut c = Value::try_from(&case("memory degraded")).unwrap();
    c["answers"]["memoryRecall"] = json!({
        "backend": "none", "why": "pinned backend unavailable: mcp iskron (no MCP tools)",
        "decisions": [], "questions": [], "rules": []
    });
    craft_store::js::parse(&c.to_string()).unwrap()
}

#[test]
fn a_recall_that_could_not_reach_the_pinned_backend_leaves_a_degraded_plan() {
    let (_, _dir, step) = run_given(unreachable(), &[], None, &Unused);
    let plan = plan_of(&step);
    let md = plan["plan_markdown"].as_str().unwrap();
    assert!(
        plan["memory"]
            .as_str()
            .unwrap()
            .starts_with("memory: not read — pinned backend unavailable: "),
        "{}",
        plan["memory"]
    );
    assert!(
        md.contains("memory: not read — the recall agent could not reach the pinned backend (pinned backend unavailable: mcp iskron (no MCP tools)); the launcher passed no records (prior decisions: 0)"),
        "{md}"
    );
    assert_eq!(plan["memoryDegraded"].as_array().map(Vec::len), Some(1));
}
