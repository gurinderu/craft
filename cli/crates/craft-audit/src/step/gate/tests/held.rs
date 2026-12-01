//! A gate that does not block: unknown, it holds a clean audit at Warning; passing, it caps
//! nothing and no resume runs it again; turned off, it is named where a gated profile took part.

use serde_json::{Value, json};

use super::{NIX, nix, open, read, record, setup};
use crate::step::tests::{Fake, RESUME, args, clean, next, scratch};
use crate::step::{Said, StartOptions, record_path, report_path, start, submit};

#[test]
fn an_unknown_gate_holds_a_clean_audit_at_warning_and_says_why() {
    let (s, tools) = (scratch(&NIX), tempfile::tempdir().unwrap());
    nix(tools.path(), "exit 0", "exit 0");
    std::fs::remove_file(tools.path().join("statix")).unwrap();
    let first = open(&s, tools.path());
    clean(&s.run, &first);
    let done = next(&s.run, &Fake::default(), &Said::default());
    assert_eq!(done["verdict"], "Warning", "{done}");
    assert!(
        done["line"]
            .as_str()
            .unwrap()
            .contains("statix is not installed"),
        "{done}"
    );
    let report = read(&report_path(&s.run));
    assert!(
        report.contains("**Warning**\n\n⚠️ At most Warning — the gate was not established locally (nix: unknown); statix is not installed"),
        "{report}"
    );
    assert_eq!(record(&s)["gate"]["status"], "unknown");
}

#[test]
fn a_passing_gate_caps_nothing_and_a_resume_never_runs_it_again() {
    let (s, tools) = (scratch(&NIX), tempfile::tempdir().unwrap());
    nix(tools.path(), "exit 0", "exit 0");
    let opts = StartOptions {
        dimensions: None,
        cwd: s.repo.clone(),
        run_dir: s.run.clone(),
        args: crate::state::Args {
            lens_agents: Some(1),
            ..args(None)
        },
        gate: Some(setup(tools.path())),
    };
    let w = Fake::default();
    let first = start(&opts, &w).unwrap();
    clean(&s.run, &first);
    let done = next(&s.run, &w, &Said::default());
    assert_eq!(done["verdict"], "INCOMPLETE", "{done}");
    assert!(
        done.get("line").is_none(),
        "a passing gate says nothing of the verdict: {done}"
    );
    let second = submit(&s.run, None, &RESUME, &w).unwrap();
    assert_eq!(second["pass"], 2, "{second}");
    assert_eq!(read(&tools.path().join("nix.log")).lines().count(), 1);
    assert_eq!(record(&s)["gate"]["status"], "pass");
}

#[test]
fn a_gate_turned_off_is_named_skipped_where_a_gated_profile_took_part_and_caps_nothing() {
    let s = scratch(&["src/a.rs", "tool.py"]);
    let opts = StartOptions {
        dimensions: None,
        cwd: s.repo.clone(),
        run_dir: s.run.clone(),
        args: args(None),
        gate: None,
    };
    let w = Fake::default();
    let first = start(&opts, &w).unwrap();
    clean(&s.run, &first);
    let done = next(&s.run, &w, &Said::default());
    assert_eq!(done["verdict"], "Approve", "{done}");
    let report = read(&report_path(&s.run));
    assert!(
        report.contains("## Gate\n\nNot run: skipped on request (`--no-gate`)"),
        "{report}"
    );
    let rec = record(&s);
    assert_eq!(rec["gate"]["status"], "skipped", "{rec}");
    assert_eq!(
        rec["gate"]["skipped"],
        "skipped on request (`--no-gate`): no tool built, linted or ran the project's code"
    );
    assert!(
        rec["notRun"]
            .as_array()
            .unwrap()
            .contains(&json!("audit:gate-skipped"))
    );
    let py = scratch(&["tool.py"]);
    let opts = StartOptions {
        dimensions: None,
        cwd: py.repo.clone(),
        run_dir: py.run.clone(),
        ..opts
    };
    let first = start(&opts, &w).unwrap();
    clean(&py.run, &first);
    next(&py.run, &w, &Said::default());
    assert!(!read(&report_path(&py.run)).contains("## Gate"));
    let rec: Value = serde_json::from_str(&read(&record_path(&py.run))).unwrap();
    assert_eq!(rec["gate"], Value::Null, "{rec}");
    assert_eq!(rec["notRun"], json!(["audit:dimensions-skipped"]));
}
