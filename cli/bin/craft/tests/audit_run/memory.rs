//! Native memory flags and recall routing, using the candidate binary over controlled hosts.
use super::fixture::{Bench, read};

#[test]
fn recall_runs_once_on_codex_and_pi_and_is_saved_on_resume() {
    for backend in ["codex", "pi"] {
        let b = Bench::new();
        let out = b.start_with(backend, "ok", &["--no-gate", "--no-dimensions"]);
        b.expect(&out, 0);
        let calls = b.calls();
        let recalled: Vec<_> = calls.iter().filter(|c| c["kind"] == "recall").collect();
        assert_eq!(recalled.len(), 1);
        let argv = recalled[0]["args"].to_string();
        assert!(!argv.contains("review-task"), "{argv}");
        let record = read(&b.path("run/record.json"));
        assert_eq!(record["memory"]["backend"], "fixture");
        b.expect(&b.resume(backend, "ok"), 0);
        assert_eq!(b.calls().len(), calls.len());
    }
}

#[test]
fn passed_memory_and_launcher_degradation_reach_the_native_report_and_record_without_recall() {
    let b = Bench::new();
    let prior = b.path("prior records.json");
    std::fs::write(
        &prior,
        r#"[{"kind":"decision","title":"known","scope":"tool.py","body":"accepted"}]"#,
    )
    .unwrap();
    let out = b.start_with(
        "codex",
        "ok",
        &[
            "--no-gate",
            "--no-dimensions",
            "--no-recall",
            "--prior-decisions",
            prior.to_str().unwrap(),
            "--recall-degraded=store unavailable",
        ],
    );
    b.expect(&out, 0);
    assert!(!b.calls().iter().any(|c| c["kind"] == "recall"));
    let record = read(&b.path("run/record.json"));
    assert_eq!(record["memory"]["passed"], 1);
    assert!(!record["memoryDegraded"].as_array().unwrap().is_empty());
    let report = std::fs::read_to_string(b.path("run/report.md")).unwrap();
    assert!(report.contains("store unavailable"), "{report}");
}

#[test]
fn a_resume_refuses_memory_options_before_spawning_a_host() {
    for extra in [
        vec!["--no-recall"],
        vec!["--prior-decisions", "absent.json"],
        vec!["--no-recall", "--recall-degraded=down"],
    ] {
        let b = Bench::new();
        let out = b
            .command("codex", "ok")
            .arg("--run")
            .arg(b.path("run"))
            .args(extra)
            .output()
            .unwrap();
        b.expect(&out, 2);
        assert!(b.calls().is_empty());
    }
}

/// A repository pinning an MCP store, on a host whose recall cannot reach it, with no memory given:
/// refused before any task, the fix named (realm @nick/craft, node #923).
#[test]
fn a_pinned_mcp_store_no_host_task_can_reach_refuses_a_start_given_no_memory() {
    let b = Bench::new();
    std::fs::write(
        b.path("repo/AGENTS.md"),
        "craft-memory: mcp iskron @nick/craft\n",
    )
    .unwrap();
    let out = b.start_with("codex", "ok", &["--no-gate", "--no-dimensions"]);
    b.expect(&out, 2);
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(
        said.contains("pinned to `mcp iskron @nick/craft`")
            && said.contains("--prior-decisions <file> --no-recall"),
        "{said}"
    );
    assert!(b.calls().is_empty(), "no task ran");
    let given = b.start_with(
        "codex",
        "ok",
        &["--no-gate", "--no-dimensions", "--no-recall"],
    );
    b.expect(&given, 0);
    // Records the launcher gave are memory given too, with no `--no-recall` beside them.
    let b = Bench::new();
    std::fs::write(
        b.path("repo/AGENTS.md"),
        "craft-memory: mcp iskron @nick/craft\n",
    )
    .unwrap();
    let prior = b.path("prior records.json");
    std::fs::write(
        &prior,
        r#"[{"kind":"decision","title":"known","scope":"tool.py","body":"accepted"}]"#,
    )
    .unwrap();
    let flags = [
        "--no-gate",
        "--no-dimensions",
        "--prior-decisions",
        prior.to_str().unwrap(),
    ];
    let out = b.start_with("codex", "ok", &flags);
    let said = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(!said.contains("memory is pinned"), "{said}");
    b.expect(&out, 0);
}

/// An audit stopped with its recall pending, resumed on a host that cannot reach the store the
/// repository now pins: refused before any task; one whose launcher gave records — which the audit
/// keeps in its memory, not its arguments — goes on (realm @nick/craft, node #923).
#[test]
fn a_resume_whose_recall_is_still_to_run_is_refused_unless_the_launcher_gave_records() {
    for gave in [false, true] {
        let b = Bench::new();
        let prior = b.path("prior records.json");
        std::fs::write(
            &prior,
            r#"[{"kind":"decision","title":"known","scope":"tool.py","body":"accepted"}]"#,
        )
        .unwrap();
        let mut flags = vec!["--no-gate", "--no-dimensions"];
        if gave {
            flags.extend(["--prior-decisions", prior.to_str().unwrap()]);
        }
        b.expect(&b.start_with("codex", "limit", &flags), 1);
        std::fs::write(
            b.path("repo/AGENTS.md"),
            "craft-memory: mcp iskron @nick/craft\n",
        )
        .unwrap();
        let before = b.calls().len();
        let out = b.resume("codex", "ok");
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

/// On OpenCode the recall runs on `memory-recall` only for a pinned MCP store; `CRAFT_MEMORY`
/// pinning the harness over an AGENTS.md MCP pin keeps it on `review-task`, as before, and its
/// records are read either way (realm @nick/craft, node #923).
#[test]
fn the_recall_runs_on_memory_recall_only_for_a_pinned_mcp_store() {
    for (env, agent) in [(None, "memory-recall"), (Some("harness"), "review-task")] {
        let b = Bench::new();
        std::fs::write(
            b.path("repo/AGENTS.md"),
            "craft-memory: mcp iskron @nick/craft\n",
        )
        .unwrap();
        let mut c = b.new_run("opencode", "ok");
        c.args(["--no-gate", "--no-dimensions"]);
        if let Some(v) = env {
            c.env("CRAFT_MEMORY", v);
        }
        b.expect(&c.output().unwrap(), 0);
        let calls = b.calls();
        let recall: Vec<_> = calls.iter().filter(|c| c["kind"] == "recall").collect();
        assert_eq!(recall.len(), 1, "{env:?}");
        let argv = recall[0]["args"].to_string();
        assert!(
            argv.contains(&format!("\"--agent\",\"{agent}\"")),
            "{env:?}: {argv}"
        );
        let record = read(&b.path("run/record.json"));
        assert_eq!(record["memory"]["backend"], "fixture", "{env:?}");
    }
}

/// The recall's prompt names the backend `CRAFT_MEMORY` alone pins (realm @nick/craft, node #923).
#[test]
fn the_recall_prompt_names_the_backend_the_environment_pins() {
    let b = Bench::new();
    let mut c = b.new_run("codex", "ok");
    c.args(["--no-gate", "--no-dimensions"])
        .env("CRAFT_MEMORY", "repo");
    b.expect(&c.output().unwrap(), 0);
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
