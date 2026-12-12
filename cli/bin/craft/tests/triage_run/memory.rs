//! The launcher's own recall on `craft triage run` (`--no-recall`, `--recall-degraded`), as the
//! audit's: no recall agent, the plan's memory line and degraded note, the flags' refusals.
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "fixture observations fail the owning test"
)]
use super::fixture::{Bench, read};

fn kinds(b: &Bench) -> Vec<String> {
    read(&b.path("run/state.json"))["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["kind"].as_str().unwrap().to_owned())
        .collect()
}

fn prior(b: &Bench) -> String {
    let p = b.path("prior records.json");
    std::fs::write(
        &p,
        r#"[{"id":"D-1","kind":"decision","title":"known","scope":"elsewhere.py","body":"accepted"}]"#,
    )
    .unwrap();
    p.display().to_string()
}

#[test]
fn no_recall_runs_no_recall_agent_and_the_plan_says_the_launcher_asked_none() {
    let b = Bench::new();
    let prior = prior(&b);
    let out = b
        .new_run("codex", "nonempty")
        .args(["--no-recall", "--prior-decisions", &prior])
        .output()
        .unwrap();
    b.expect(&out, 0);
    assert_eq!(kinds(&b), ["gatherReport", "validate", "plan"]);
    let plan = read(&b.path("run/plan.json"));
    assert_eq!(
        plan["memory"],
        "memory: none — not recalled — the launcher asked for none (--no-recall): only its own records apply; plus 1 passed by the launcher"
    );
    assert!(plan.get("memoryDegraded").is_none(), "{plan}");
    let record = read(&b.path("run/record.json"));
    assert_eq!(record["memory"]["passed"], 1);
}

#[test]
fn recall_degraded_reaches_the_plan_as_a_degraded_note() {
    let b = Bench::new();
    let prior = prior(&b);
    let out = b
        .new_run("pi", "nonempty")
        .args([
            "--no-recall",
            "--prior-decisions",
            &prior,
            "--recall-degraded=iskron_search refused",
        ])
        .output()
        .unwrap();
    b.expect(&out, 0);
    assert_eq!(kinds(&b), ["gatherReport", "validate", "plan"]);
    let plan = read(&b.path("run/plan.json"));
    assert_eq!(
        plan["memoryDegraded"],
        serde_json::json!([
            "memory: the launcher's recall may not have read the whole store (iskron_search refused): only the records it handed on were applied"
        ])
    );
    let record = read(&b.path("run/record.json"));
    assert_eq!(record["memory"]["recallDegraded"], "iskron_search refused");
}

#[test]
fn recall_degraded_is_taken_only_with_an_equals_sign_a_text_and_no_recall() {
    for extra in [
        &["--no-recall", "--recall-degraded"][..],
        &["--no-recall", "--recall-degraded", "kg refused"][..],
        &["--no-recall", "--recall-degraded="][..],
        &["--no-recall", "--recall-degraded= \u{1b} "][..],
        &["--recall-degraded=q refused"][..],
    ] {
        let b = Bench::new();
        let out = b.new_run("codex", "ok").args(extra).output().unwrap();
        assert_eq!(out.status.code(), Some(2), "{extra:?}");
        assert!(b.calls().is_empty(), "{extra:?}");
        assert!(!b.path("run/state.json").exists(), "{extra:?}");
    }
}

#[test]
fn a_resume_refuses_memory_options_before_spawning_a_host() {
    for extra in [
        vec!["--no-recall"],
        vec!["--no-recall", "--recall-degraded=down"],
    ] {
        let b = Bench::new();
        b.expect(&b.start("codex", "ok"), 0);
        let before = b.calls().len();
        let out = b
            .command("codex", "ok")
            .arg("--run")
            .arg(b.path("run"))
            .args(extra)
            .output()
            .unwrap();
        b.expect(&out, 2);
        assert_eq!(b.calls().len(), before);
    }
}

#[test]
fn the_step_protocols_start_takes_the_launchers_recall_too() {
    let b = Bench::new();
    let prior = prior(&b);
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_craft"))
        .args([
            "triage",
            "start",
            "--no-recall",
            "--prior-decisions",
            &prior,
        ])
        .arg("--recall-degraded=store down")
        .arg("--report")
        .arg(b.path("report.md"))
        .arg("--run-dir")
        .arg(b.path("run"))
        .arg("--cwd")
        .arg(b.path("repo"))
        .env("HOME", b.path("home"))
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let args = &read(&b.path("run/state.json"))["args"];
    assert_eq!(args["noRecall"], true);
    assert_eq!(args["recallDegraded"], "store down");
}

/// A repository pinning an MCP store, on a host whose recall cannot reach it, with no memory given:
/// refused before any task, the fix named; given memory, it runs (realm @nick/craft, node #923).
#[test]
fn a_pinned_mcp_store_no_host_task_can_reach_refuses_a_start_given_no_memory() {
    let b = Bench::new();
    std::fs::write(
        b.path("repo/AGENTS.md"),
        "craft-memory: mcp iskron @nick/craft\n",
    )
    .unwrap();
    let out = b.new_run("pi", "nonempty").output().unwrap();
    b.expect(&out, 2);
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(
        said.contains("pinned to `mcp iskron @nick/craft`")
            && said.contains("--prior-decisions <file> --no-recall"),
        "{said}"
    );
    assert!(b.calls().is_empty(), "no task ran");
    let prior = prior(&b);
    for given in [&["--prior-decisions", &prior][..], &["--no-recall"][..]] {
        let b = Bench::new();
        std::fs::write(
            b.path("repo/AGENTS.md"),
            "craft-memory: mcp iskron @nick/craft\n",
        )
        .unwrap();
        let out = b.new_run("pi", "nonempty").args(given).output().unwrap();
        b.expect(&out, 0);
    }
}

/// A triage stopped while gathering has handed out no recall yet: resumed on a host that cannot
/// reach the store the repository now pins, it is refused before any task; one whose launcher gave
/// records goes on (realm @nick/craft, node #923).
#[test]
fn a_resume_whose_recall_is_still_to_run_is_refused_unless_the_launcher_gave_records() {
    for gave in [false, true] {
        let b = Bench::new();
        let prior = prior(&b);
        let mut start = b.new_run("pi", "limit");
        if gave {
            start.args(["--prior-decisions", &prior]);
        }
        b.expect(&start.output().unwrap(), 1);
        assert!(
            !kinds(&b).iter().any(|k| k == "recall"),
            "stopped before its recall"
        );
        std::fs::write(
            b.path("repo/AGENTS.md"),
            "craft-memory: mcp iskron @nick/craft\n",
        )
        .unwrap();
        let before = b.calls().len();
        let out = b.resume("pi", "nonempty");
        let said = String::from_utf8_lossy(&out.stdout).into_owned();
        if gave {
            b.expect(&out, 0);
        } else {
            b.expect(&out, 2);
            assert!(
                said.contains("recall has not run yet but cannot reach it here"),
                "{said}"
            );
            assert_eq!(b.calls().len(), before, "no task ran");
        }
    }
}

/// The recall's prompt names the backend `CRAFT_MEMORY` alone pins, read when the run started
/// (realm @nick/craft, node #923).
#[test]
fn the_recall_prompt_names_the_backend_the_environment_pins() {
    let b = Bench::new();
    let out = b
        .new_run("pi", "nonempty")
        .env("CRAFT_MEMORY", "repo")
        .output()
        .unwrap();
    b.expect(&out, 0);
    let state = read(&b.path("run/state.json"));
    let recall = state["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["kind"] == "recall")
        .expect("a recall task");
    let prompt = recall["prompt"].as_str().unwrap();
    assert!(
        prompt.contains("Backend: the project pins `repo` (CRAFT_MEMORY)"),
        "{prompt}"
    );
}
