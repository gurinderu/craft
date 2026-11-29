//! The gate an audit's start runs, its tools stand-ins on a PATH of their own: red, it blocks the
//! audit before any lens; unknown, it holds an Approve at Warning; its seeds reach the lenses and
//! the verifiers; turned off, it is named; a resume never runs it again.

use std::path::Path;
use std::time::Duration;

use craft_review::gate::GateSetup;
use serde_json::{Value, json};

use super::scope;
use crate::step::tests::{Fake, RESUME, Scratch, answer, args, clean, found, ids, next, scratch};
use crate::step::{StartOptions, record_path, report_path, start, submit, unread_path};

#[path = "../../../../../test-support/exe.rs"]
mod exe;

fn tool(dir: &Path, name: &str, script: &str) {
    exe::write_executable(&dir.join(name), &format!("#!/bin/sh\n{script}\n")).unwrap();
}

fn setup(tools: &Path) -> GateSetup {
    GateSetup {
        budget: Duration::from_secs(30),
        path: Some(tools.as_os_str().to_owned()),
        ..GateSetup::default()
    }
}

fn open(s: &Scratch, tools: &Path) -> Value {
    let opts = StartOptions {
        cwd: s.repo.clone(),
        run_dir: s.run.clone(),
        args: args(None),
        gate: Some(setup(tools)),
    };
    start(&opts, &Fake::default()).unwrap()
}

fn read(p: &Path) -> String {
    std::fs::read_to_string(p).unwrap()
}

fn record(s: &Scratch) -> Value {
    serde_json::from_str(&read(&record_path(&s.run))).unwrap()
}

/// The Nix linters answering clean, `nix` as `flake` says, each call logged to `nix.log`.
fn nix(tools: &Path, flake: &str) {
    let log = tools.join("nix.log");
    tool(
        tools,
        "nix",
        &format!("echo \"$*\" >> '{}'\n{flake}", log.display()),
    );
    tool(tools, "statix", "exit 0");
    tool(tools, "deadnix", "exit 0");
}

const NIX: [&str; 3] = ["flake.nix", "a.nix", "tool.py"];

/// A red gate's record: Block, the gate failed, each lens it kept from running named.
fn red_record(rec: &Value) {
    assert_eq!(rec["verdict"], "Block");
    assert_eq!(rec["gate"]["status"], "fail", "{rec}");
    assert_eq!(rec["gate"]["tracks"][0]["profile"], "nix");
    let not_run: Vec<&str> = rec["notRun"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    for profile in ["nix", "general"] {
        let named = format!("audit:gate-red:{profile}:");
        assert!(not_run.iter().any(|n| n.starts_with(&named)), "{not_run:?}");
    }
}

#[test]
fn a_red_gate_blocks_before_any_lens_names_each_lens_not_run_and_no_resume_runs_one() {
    let (s, tools) = (scratch(&NIX), tempfile::tempdir().unwrap());
    nix(
        tools.path(),
        "echo 'error: attribute x missing' >&2; exit 1",
    );
    let done = open(&s, tools.path());
    assert_eq!(
        (done["done"].clone(), done["verdict"].clone()),
        (json!(true), json!("Block")),
        "{done}"
    );
    assert!(ids(&done).is_empty(), "{done}");
    assert!(
        done["line"]
            .as_str()
            .is_some_and(|l| l.starts_with("⛔ Block — mechanical gate is red (nix)")),
        "{done}"
    );
    let st = crate::step::status(&s.run).unwrap();
    assert_eq!(st["line"], done["line"], "{st}");
    assert!(
        done.get("unread").is_none() && done.get("resume").is_none(),
        "{done}"
    );
    assert!(!unread_path(&s.run).exists());
    let report = read(&report_path(&s.run));
    for said in [
        "**Block**\n\n⛔ Block — mechanical gate is red (nix).",
        "- Lenses of nix NOT RUN (gate red): ",
        "- Lenses of general NOT RUN (gate red): ",
        "## Gate\n\n- **nix**: FAIL",
        "  - Failed: nix flake check: error: attribute x missing",
    ] {
        assert!(report.contains(said), "{said}\n{report}");
    }
    red_record(&record(&s));
    let again = submit(&s.run, None, &RESUME, &Fake::default()).unwrap_err();
    assert!(matches!(again, crate::AuditError::GateRed(_)), "{again}");
    assert_eq!(read(&tools.path().join("nix.log")).lines().count(), 1);
}

#[test]
fn an_unknown_gate_holds_a_clean_audit_at_warning_and_says_why() {
    let (s, tools) = (scratch(&NIX), tempfile::tempdir().unwrap());
    nix(tools.path(), "exit 0");
    std::fs::remove_file(tools.path().join("statix")).unwrap();
    let first = open(&s, tools.path());
    clean(&s.run, &first);
    let done = next(&s.run, &Fake::default(), &crate::step::Said::default());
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
    nix(tools.path(), "exit 0");
    let opts = StartOptions {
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
    let done = next(&s.run, &w, &crate::step::Said::default());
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

/// A Rust file no Cargo package holds and the repository's own semgrep rules, which find one
/// WARNING in it: a Medium seed the verifier is handed with how the gate ran semgrep.
fn semgrep(tools: &Path) {
    tool(
        tools,
        "semgrep",
        r#"printf '%s' '{"results":[{"check_id":"no-unwrap","path":"src/a.rs","start":{"line":1},"extra":{"severity":"WARNING","message":"unwrap in library code"}}],"errors":[],"paths":{"scanned":["src/a.rs"]}}'"#,
    );
}

#[test]
fn a_tool_seed_reaches_the_lenses_of_its_files_and_its_verifier_with_the_gate_provenance() {
    let (s, tools) = (
        scratch(&["src/a.rs", "src/b.rs", ".semgrep/rules.yml"]),
        tempfile::tempdir().unwrap(),
    );
    semgrep(tools.path());
    let first = open(&s, tools.path());
    let tasks = first["tasks"].as_array().unwrap();
    let prompt = |t: &Value| read(Path::new(t["promptFile"].as_str().unwrap()));
    let on_a = tasks
        .iter()
        .find(|t| prompt(t).contains("- `src/a.rs`"))
        .unwrap();
    let said = prompt(on_a);
    assert!(
        said.contains("ALREADY-FOUND") && said.contains("src/a.rs:1 unwrap in library code"),
        "{said}"
    );
    let on_b = tasks
        .iter()
        .find(|t| prompt(t).contains("- `src/b.rs`"))
        .unwrap();
    assert!(
        !prompt(on_b).contains("ALREADY-FOUND"),
        "a lens of another file is told nothing"
    );
    clean(&s.run, &first);
    let verify = next(&s.run, &Fake::default(), &crate::step::Said::default());
    assert_eq!(verify["phase"], "verify", "{verify}");
    let v = read(Path::new(
        verify["tasks"][0]["promptFile"].as_str().unwrap(),
    ));
    assert!(v.contains("unwrap in library code"), "{v}");
    assert!(v.contains("The gate invoked the tools as: \""), "{v}");
    assert!(v.contains("`semgrep scan --json"), "{v}");
    let vote = json!({"index": 0, "refuted": false, "citedLineMatches": true, "reachable": true,
        "premiseSupported": true, "behaviourIntended": false, "harmSupported": true,
        "confirmedHarmLevel": "outage", "reason": "semgrep says so again"});
    answer(
        &s.run,
        ids(&verify)[0].as_str(),
        &json!({"verdicts": [vote]}),
    );
    let done = next(&s.run, &Fake::default(), &crate::step::Said::default());
    assert_eq!(done["verdict"], "Warning", "{done}");
    let rec = record(&s);
    assert_eq!(rec["gate"]["tracks"][0]["seeds"], 1, "{rec}");
    assert_eq!(rec["findings"]["bySeverity"]["Medium"], 1, "{rec}");
}

#[test]
fn a_lens_finding_verified_beside_no_seed_is_told_no_gate() {
    let (s, tools) = (scratch(&["src/a.rs"]), tempfile::tempdir().unwrap());
    let first = open(&s, tools.path());
    let lens = ids(&first);
    let f = crate::step::tests::finding("Medium", "src/a.rs");
    answer(&s.run, &lens[0], &found(&[f]));
    for id in &lens[1..] {
        answer(&s.run, id, &found(&[]));
    }
    let verify = next(&s.run, &Fake::default(), &crate::step::Said::default());
    let v = read(Path::new(
        verify["tasks"][0]["promptFile"].as_str().unwrap(),
    ));
    assert!(!v.contains("The gate invoked the tools"), "{v}");
}

#[test]
fn a_gate_turned_off_is_named_skipped_where_a_gated_profile_took_part_and_caps_nothing() {
    let s = scratch(&["src/a.rs", "tool.py"]);
    let opts = StartOptions {
        cwd: s.repo.clone(),
        run_dir: s.run.clone(),
        args: args(None),
        gate: None,
    };
    let w = Fake::default();
    let first = start(&opts, &w).unwrap();
    clean(&s.run, &first);
    let done = next(&s.run, &w, &crate::step::Said::default());
    assert_eq!(done["verdict"], "Approve", "{done}");
    let report = read(&report_path(&s.run));
    assert!(
        report.contains("## Gate\n\nNot run: skipped on request (`--no-gate`)"),
        "{report}"
    );
    let rec = record(&s);
    assert_eq!(rec["gate"]["status"], "skipped", "{rec}");
    assert!(
        rec["notRun"]
            .as_array()
            .unwrap()
            .contains(&json!("audit:gate-skipped"))
    );
    let py = scratch(&["tool.py"]);
    let opts = StartOptions {
        cwd: py.repo.clone(),
        run_dir: py.run.clone(),
        ..opts
    };
    let first = start(&opts, &w).unwrap();
    clean(&py.run, &first);
    next(&py.run, &w, &crate::step::Said::default());
    assert!(!read(&report_path(&py.run)).contains("## Gate"));
    let rec: Value = serde_json::from_str(&read(&record_path(&py.run))).unwrap();
    assert_eq!(rec["gate"], Value::Null, "{rec}");
    assert_eq!(rec["notRun"], json!([]));
}

#[test]
fn an_audit_of_one_packages_path_lints_that_package_alone_by_name() {
    let (s, tools) = (
        scratch(&["crates/a/Cargo.toml", "crates/a/src/lib.rs"]),
        tempfile::tempdir().unwrap(),
    );
    std::fs::write(
        s.repo.join("crates/a/Cargo.toml"),
        "[package]\nname = \"a\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    let log = tools.path().join("cargo.log");
    tool(
        tools.path(),
        "cargo",
        &format!("echo \"$*\" >> '{}'", log.display()),
    );
    let opts = StartOptions {
        cwd: s.repo.clone(),
        run_dir: s.run,
        args: crate::state::Args {
            paths: vec!["crates/a".into()],
            ..args(None)
        },
        gate: Some(setup(tools.path())),
    };
    start(&opts, &Fake::default()).unwrap();
    let ran = read(&log);
    let first = ran.lines().next().unwrap_or_default();
    assert!(
        first.starts_with("clippy --manifest-path crates/a/Cargo.toml -p a "),
        "{ran}"
    );
}

#[test]
fn the_gate_is_scoped_to_the_one_path_an_audit_is_given_and_to_none_of_several() {
    assert_eq!(scope(&["cli/".into()]).as_deref(), Some("cli"));
    assert_eq!(scope(&[]), None);
    assert_eq!(scope(&["a".into(), "b".into()]), None);
}
