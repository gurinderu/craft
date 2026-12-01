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
