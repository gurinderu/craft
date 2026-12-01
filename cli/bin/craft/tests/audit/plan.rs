//! The launch plans `craft audit start | submit` hand the Claude Code driver (realm @nick/craft,
//! node #841): every pending task planned, the Rust dimensions on craft's own agents, a deadline
//! the driver saw abandoning its task, and a launch-plan memo that cannot be saved never costing
//! a landed step.

use serde_json::Value;

use super::{Scratch, craft, ok, scratch, start, submit};

/// `tasks`' plans, each with its id.
fn plans(step: &Value) -> Vec<(String, Value)> {
    step["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| (t["id"].as_str().unwrap().to_owned(), t["plan"].clone()))
        .collect()
}

/// A Rust crate with `unsafe` code beside a Python script.
fn crate_scratch() -> Scratch {
    let s = scratch(&["src/lib.rs", "tool.py"]);
    std::fs::write(
        s.repo.join("Cargo.toml"),
        "[package]\nname = \"x\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .unwrap();
    std::fs::write(
        s.repo.join("src/lib.rs"),
        "pub fn f(p: *const u8) -> u8 { unsafe { *p } }\n",
    )
    .unwrap();
    s
}

#[test]
fn every_pending_task_is_planned_the_rust_dimensions_on_crafts_own_agents() {
    let s = crate_scratch();
    let first = start(&s, &["--dimensions", "--no-gate"]);
    let planned = plans(&first);
    assert!(!planned.is_empty(), "{first}");
    for (id, plan) in &planned {
        assert_eq!(plan["deadlineMs"], 5_400_000, "{id}: {plan}");
        assert_eq!(plan["floorMs"], 60_000, "{id}: {plan}");
    }
    let agent_of = |id: &str| {
        let (_, plan) = planned.iter().find(|(i, _)| i == id).unwrap();
        (plan["agent"].clone(), plan["fallback"].clone())
    };
    for (id, agent) in [
        ("dimension-1-rust-security", "craft:rust-security-scanner"),
        ("dimension-1-rust-miri", "craft:rust-miri"),
        (
            "dimension-1-rust-crate-decomposition",
            "craft:rust-architecture-reviewer",
        ),
    ] {
        assert_eq!(
            agent_of(id),
            (Value::from(agent), Value::from("default-degraded")),
            "{id}"
        );
    }
    assert_eq!(
        agent_of("lens-1-rust-correctness-0"),
        (
            Value::from("craft:review-task"),
            Value::from("default-quiet")
        )
    );
}

#[test]
fn a_deadline_the_driver_saw_abandons_its_task_and_the_next_tasks_are_planned() {
    let s = crate_scratch();
    let first = start(&s, &["--no-gate"]);
    let ids: Vec<String> = plans(&first).into_iter().map(|(id, _)| id).collect();
    let (gone, kept) = (&ids[0], &ids[1]);
    let run = s.run.display().to_string();
    // A note first, so the run keeps observations the submit must then forget.
    let seen = format!(
        r#"{{"round":1,"tasks":[{{"id":"{gone}","on":"named","agent":"craft:review-task","got":"deadline"}}]}}"#
    );
    ok(&craft(
        &s,
        &["audit", "note", "--run", &run, "--observed", &seen],
    ));
    assert!(s.run.join("host-observed.json").exists());
    let next = submit(&s, &["--observed", &seen]);
    let next_ids: Vec<String> = plans(&next).into_iter().map(|(id, _)| id).collect();
    assert!(
        !next_ids.contains(gone),
        "abandoned, never handed out again: {next}"
    );
    assert!(next_ids.contains(kept), "{next}");
    for (id, plan) in plans(&next) {
        assert_eq!(plan["agent"], "craft:review-task", "{id}: {plan}");
    }
    let state: Value =
        serde_json::from_str(&std::fs::read_to_string(s.run.join("state.json")).unwrap()).unwrap();
    let task = state["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == gone.as_str())
        .unwrap();
    assert_eq!(task["abandoned"], true, "{task}");
    assert!(
        !s.run.join("host-observed.json").exists(),
        "the submit took what the run kept"
    );
}

#[test]
fn a_launch_plan_memo_that_cannot_be_saved_still_prints_the_started_step() {
    let s = scratch(&["tool.py"]);
    std::fs::create_dir_all(s.run.join("host-plan.json")).unwrap();
    let repo = s.repo.display().to_string();
    let run = s.run.display().to_string();
    let out = craft(
        &s,
        &[
            "audit",
            "start",
            "--cwd",
            &repo,
            "--run-dir",
            &run,
            "--no-recall",
            "--no-dimensions",
            "--no-gate",
        ],
    );
    let step = ok(&out);
    assert!(!plans(&step).is_empty(), "{step}");
    let log = step["hostLog"].to_string();
    assert!(log.contains("host-plan.json"), "{step}");
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("host-plan.json"),
        "said on stderr too"
    );
}

#[test]
fn a_resume_tries_again_the_agent_an_earlier_session_retired() {
    let s = crate_scratch();
    let first = start(&s, &["--no-gate"]);
    let id = plans(&first)[0].0.clone();
    let fell = format!(
        r#"{{"round":1,"tasks":[{{"id":"{id}","on":"named","agent":"craft:review-task","got":"threw","said":"Error: Agent type 'craft:review-task' not found"}},{{"id":"{id}","on":"default","agent":"craft:review-task","got":"empty"}}]}}"#
    );
    let retried = submit(&s, &["--observed", &fell]);
    assert!(!plans(&retried).is_empty(), "{retried}");
    for (task, plan) in plans(&retried) {
        assert_eq!(plan["agent"], Value::Null, "{task}: {plan}");
        assert_eq!(plan["insteadOf"], "craft:review-task", "{task}: {plan}");
    }
    let memo = || -> Value {
        serde_json::from_str(&std::fs::read_to_string(s.run.join("host-plan.json")).unwrap())
            .unwrap()
    };
    assert_eq!(memo()["submittedRound"], 1, "{}", memo());
    let resumed = submit(&s, &["--resume"]);
    let planned = plans(&resumed);
    assert!(!planned.is_empty(), "{resumed}");
    for (task, plan) in planned {
        assert_eq!(plan["agent"], "craft:review-task", "{task}: {plan}");
    }
    assert!(memo().get("retired").is_none(), "{}", memo());
    assert!(memo().get("submittedRound").is_none(), "{}", memo());
}
