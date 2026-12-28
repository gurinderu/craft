//! Each task's plan by its kind and agent, as the Workflow driver ran it before the binary planned
//! it (realm @nick/craft, node #841).

use serde_json::{Value, json};

use super::{Fallback, Plan, TASK_AGENT, agents, deadline_ms, floor_ms, is_shipped, plan, shipped};

fn none(_: &str) -> bool {
    false
}

fn planned(task: &Value) -> Plan {
    plan(task, none)
}

#[test]
fn each_kind_has_its_deadline_and_any_other_the_default() {
    for (kind, ms) in [
        ("scout", 900_000),
        ("recall", 900_000),
        ("warmup", 900_000),
        ("touched", 900_000),
        ("lens", 5_400_000),
        ("criticLens", 5_400_000),
        ("extra", 5_400_000),
        ("seam", 5_400_000),
        ("dimension", 5_400_000),
        ("verify", 1_800_000),
        ("dedup", 1_800_000),
        ("plan", 1_800_000),
    ] {
        assert_eq!(deadline_ms(Some(kind)), ms, "{kind}");
    }
    assert_eq!(deadline_ms(None), 1_800_000);
}

#[test]
fn every_deadline_leaves_headroom_over_the_longest_real_agent_and_none_passes_90_minutes() {
    // Maxima measured across two real runs (213 agents). The clock starts at dispatch, so a
    // deadline covers queue wait plus execution: 1.5x over the execution maximum keeps the queue
    // term inside it — bare clearance fired on agents merely queued, and 23 findings cost 172
    // verification agents. Past 90 minutes no deadline rescues a stalled run.
    for (kind, secs) in [("verify", 811), ("lens", 2791), ("scout", 127)] {
        let ms = deadline_ms(Some(kind));
        assert!(ms >= secs * 1500, "{kind}: {ms}ms under 1.5x of {secs}s");
        assert!(ms <= 90 * 60 * 1000, "{kind}: {ms}ms");
    }
}

#[test]
fn the_floor_is_a_minute_or_half_a_shorter_budget() {
    assert_eq!(floor_ms(1_800_000), 60_000);
    assert_eq!(floor_ms(120_000), 60_000);
    assert_eq!(floor_ms(119_999), 59_999);
    assert_eq!(floor_ms(100_000), 50_000);
    assert_eq!(floor_ms(1), 0);
}

#[test]
fn a_consumer_agent_runs_by_its_own_name_and_model_with_no_fallback() {
    let p = planned(
        &json!({"kind": "extra", "model": "opus", "consumerAgent": "team.reviewer", "agentType": "rust-reviewer"}),
    );
    assert_eq!(
        p,
        Plan {
            agent: Some("team.reviewer".into()),
            model: None,
            deadline_ms: 5_400_000,
            floor_ms: 60_000,
            fallback: Fallback::None,
            instead_of: None,
        }
    );
}

#[test]
fn a_shipped_agent_runs_under_the_plugin_prefix_and_falls_back_degraded() {
    for (token, name) in [
        ("rust-reviewer", "craft:rust-reviewer"),
        ("nix-reviewer", "craft:nix-reviewer"),
        ("rust-security-scanner", "craft:rust-security-scanner"),
        ("rust-miri", "craft:rust-miri"),
        (
            "rust-architecture-reviewer",
            "craft:rust-architecture-reviewer",
        ),
    ] {
        let p = planned(&json!({"kind": "lens", "model": "sonnet", "agentType": token}));
        assert_eq!(p.agent.as_deref(), Some(name));
        assert_eq!(p.model.as_deref(), Some("sonnet"));
        assert_eq!(
            (p.fallback, p.instead_of),
            (Fallback::DefaultDegraded, None)
        );
    }
}

#[test]
fn a_retired_agent_is_planned_straight_onto_the_default_in_its_place() {
    let typed = json!({"kind": "lens", "model": "opus", "agentType": "rust-reviewer"});
    let p = plan(&typed, |a| a == "craft:rust-reviewer");
    assert_eq!(p.agent, None);
    assert_eq!(p.model.as_deref(), Some("opus"));
    assert_eq!(p.fallback, Fallback::DefaultDegraded);
    assert_eq!(p.instead_of.as_deref(), Some("craft:rust-reviewer"));
    let lean = plan(&json!({"kind": "verify", "model": "haiku"}), |a| {
        a == TASK_AGENT
    });
    assert_eq!(
        (lean.agent, lean.fallback, lean.instead_of.as_deref()),
        (None, Fallback::DefaultQuiet, Some(TASK_AGENT))
    );
}

#[test]
fn an_agent_the_plugin_does_not_ship_runs_on_the_default_from_the_start() {
    let p = planned(&json!({"kind": "lens", "model": "opus", "agentType": "no-such-agent"}));
    assert_eq!(p.agent, None);
    assert_eq!(p.fallback, Fallback::DefaultDegraded);
    assert_eq!(p.instead_of.as_deref(), Some("no-such-agent"));
}

#[test]
fn an_untyped_task_runs_on_the_lean_agent_but_recall_and_warmup_on_the_default() {
    let lens = planned(&json!({"kind": "lens", "model": "opus"}));
    assert_eq!(lens.agent.as_deref(), Some(TASK_AGENT));
    assert_eq!(lens.fallback, Fallback::DefaultQuiet);
    for kind in ["recall", "warmup"] {
        let p = planned(&json!({"kind": kind, "model": "haiku"}));
        assert_eq!((p.agent, p.fallback), (None, Fallback::None), "{kind}");
        assert_eq!(p.deadline_ms, 900_000);
    }
    let kindless = planned(&json!({"model": "haiku"}));
    assert_eq!((kindless.agent, kindless.fallback), (None, Fallback::None));
}

#[test]
fn only_claude_codes_own_model_names_pass() {
    for m in ["opus", "sonnet", "haiku"] {
        assert_eq!(planned(&json!({"model": m})).model.as_deref(), Some(m));
    }
    assert_eq!(planned(&json!({"model": "gpt"})).model, None);
}

#[test]
fn the_plan_travels_in_camel_case_its_default_agent_as_null() {
    let p = planned(&json!({"kind": "recall", "model": "haiku"}));
    assert_eq!(
        json!(p),
        json!({"agent": null, "model": "haiku", "deadlineMs": 900_000, "floorMs": 60_000, "fallback": "none"})
    );
    let stood = plan(
        &json!({"kind": "lens", "agentType": "rust-reviewer"}),
        |_| true,
    );
    assert_eq!(json!(stood)["fallback"], "default-degraded");
    assert_eq!(json!(stood)["insteadOf"], "craft:rust-reviewer");
    assert_eq!(
        json!(planned(&json!({"kind": "lens"})))["fallback"],
        "default-quiet"
    );
}

#[test]
fn shipped_names_the_plugins_agents_and_nothing_else() {
    assert_eq!(shipped("rust-reviewer"), Some("craft:rust-reviewer"));
    assert_eq!(shipped("craft:rust-reviewer"), None);
    for name in [
        TASK_AGENT,
        "craft:rust-reviewer",
        "craft:nix-reviewer",
        "craft:rust-security-scanner",
        "craft:rust-miri",
        "craft:rust-architecture-reviewer",
    ] {
        assert!(is_shipped(name), "{name}");
        // Notes a run kept while the plugin went by its other name.
        let other = name.replacen("craft:", "craft-review:", 1);
        assert!(is_shipped(&other), "{other}");
    }
    for name in [
        "rust-reviewer",
        "no-such-agent",
        "team.reviewer",
        "craft-review:no-such-agent",
        "craft-reviewer:rust-reviewer",
        "my-craft-review:rust-reviewer",
        "craft-developer:rust-reviewer",
    ] {
        assert!(!is_shipped(name), "{name}");
    }
}

#[test]
fn every_agent_a_plan_names_is_one_the_claude_code_plugin_registers() {
    // The plugin registers each `integrations/claude-code/agents/<name>.md` as `craft:<name>` by
    // its frontmatter's name; a plan naming any other fails at launch and runs on the default
    // agent, its rubric lost.
    let dir = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../integrations/claude-code/agents"
    );
    let names: Vec<_> = agents().collect();
    assert_eq!(names.len(), 6, "{names:?}");
    for agent in names {
        let bare = agent
            .strip_prefix("craft:")
            .unwrap_or_else(|| panic!("{agent} is not under the plugin's prefix"));
        let path = format!("{dir}/{bare}.md");
        let body = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
        let front = body
            .strip_prefix("---\n")
            .and_then(|b| b.split_once("\n---\n"))
            .map_or_else(|| panic!("{path} has no frontmatter"), |(f, _)| f);
        assert!(
            front.lines().any(|l| l == format!("name: {bare}")),
            "{path} does not register as {agent}"
        );
    }
}
