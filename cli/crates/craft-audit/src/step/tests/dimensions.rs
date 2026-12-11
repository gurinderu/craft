//! The dimensions through the audit's steps (realm @nick/craft, node #774): handed out beside the
//! lenses outside their budget, the Rust ones a Rust track needs on their agents, an answer without
//! evidence refused, missing execution holding Warning with only interrupted work retried on resume,
//! and their findings verified as a lens's — an unused-crate candidate at any severity.

use serde_json::{Value, json};

use super::{Fake, RESUME, Scratch, answer, args, finding, found, ids, next, scratch};
use crate::dimensions::DimensionSetup;
use crate::state::Args;
use crate::step::{Said, StartOptions, report_path, start};

mod rust_completeness;

/// Starts a run over `s` with its dimensions on, asking no code graph.
fn open(s: &Scratch, args: Args, w: &Fake) -> Value {
    let opts = StartOptions {
        cwd: s.repo.clone(),
        run_dir: s.run.clone(),
        args,
        gate: None,
        dimensions: Some(DimensionSetup::default()),
    };
    start(&opts, w).unwrap()
}

/// A dimension's answer with `findings`, naming its evidence.
fn seen(findings: &[Value]) -> Value {
    json!({"lens": "d", "findings": findings, "evidence": "Evidence: read every file"})
}

/// Every pending task of `step` answered clean, a dimension with its evidence, but `skip`.
fn clean_but(run: &std::path::Path, step: &Value, skip: &[&str]) {
    for id in ids(step).iter().filter(|i| !skip.contains(&i.as_str())) {
        let a = if id.starts_with("dimension-") {
            seen(&[])
        } else {
            found(&[])
        };
        answer(run, id, &a);
    }
}

fn dimension_ids(step: &Value) -> Vec<String> {
    ids(step)
        .into_iter()
        .filter(|i| i.starts_with("dimension-"))
        .collect()
}

fn state(s: &Scratch) -> crate::state::AuditState {
    crate::state::load(&s.run).unwrap()
}

#[test]
fn each_language_independent_dimension_is_handed_out_once_beside_the_lenses_outside_the_budget() {
    let s = scratch(&["tool.py", "lib.py"]);
    let step = open(&s, args(Some(1)), &Fake::default());
    let lenses = ids(&step).iter().filter(|i| i.starts_with("lens-")).count();
    assert_eq!(lenses, 1, "{step}");
    assert_eq!(
        dimension_ids(&step),
        [
            "dimension-1-architecture",
            "dimension-1-dead-code",
            "dimension-1-duplication",
            "dimension-1-test-health"
        ]
    );
    let st = state(&s);
    let arch = st
        .tasks
        .iter()
        .find(|t| t.id == "dimension-1-architecture")
        .unwrap();
    assert_eq!(arch.agent_type, None);
    assert!(
        arch.prompt
            .contains("CODE GRAPH: none — no review profile directory"),
        "{}",
        arch.prompt
    );
    assert!(
        arch.prompt.contains("2 file(s): general 2"),
        "{}",
        arch.prompt
    );
    let dup = st
        .tasks
        .iter()
        .find(|t| t.id == "dimension-1-duplication")
        .unwrap();
    assert!(!dup.prompt.contains("CODE GRAPH"), "{}", dup.prompt);
}

/// A repository with a Rust crate: `lib` its `src/lib.rs` text, `manifest` its Cargo.toml.
fn rust(lib: &str, manifest: &str) -> Scratch {
    let s = scratch(&["src/lib.rs", "Cargo.toml"]);
    std::fs::write(s.repo.join("src/lib.rs"), lib).unwrap();
    std::fs::write(s.repo.join("Cargo.toml"), manifest).unwrap();
    s
}

#[test]
fn a_rust_track_adds_the_rust_dimensions_it_needs_each_on_its_agent() {
    let manifest = "[package]\nname = \"p\"\nversion = \"0.1.0\"\n";
    let s = rust("pub unsafe fn f() {}\n", manifest);
    let step = open(&s, args(Some(1)), &Fake::default());
    let got = dimension_ids(&step);
    for d in crate::dimensions::RUST {
        assert!(got.contains(&format!("dimension-1-{d}")), "{d}: {got:?}");
    }
    let st = state(&s);
    let agent = |id: &str| {
        let t = st.tasks.iter().find(|t| t.id == id).unwrap();
        serde_json::to_value(t.agent_type).unwrap()
    };
    assert_eq!(
        agent("dimension-1-rust-security"),
        json!("rust-security-scanner")
    );
    assert_eq!(agent("dimension-1-rust-miri"), json!("rust-miri"));
    let miri = st
        .tasks
        .iter()
        .find(|t| t.id == "dimension-1-rust-miri")
        .unwrap();
    assert!(miri.prompt.contains("- src/lib.rs"), "{}", miri.prompt);
    let semver = st
        .tasks
        .iter()
        .find(|t| t.id == "dimension-1-rust-semver")
        .unwrap();
    assert!(
        semver.prompt.contains("p (Cargo.toml)"),
        "{}",
        semver.prompt
    );
}

#[test]
fn a_rust_track_with_no_unsafe_and_no_published_library_names_miri_and_semver_not_needed() {
    let manifest = "[package]\nname = \"p\"\npublish = false\n";
    let s = rust("pub fn f() {}\n", manifest);
    let w = Fake::default();
    let step = open(&s, args(None), &w);
    let got = dimension_ids(&step);
    assert!(
        !got.iter()
            .any(|i| i.ends_with("rust-miri") || i.ends_with("rust-semver")),
        "{got:?}"
    );
    assert!(got.contains(&"dimension-1-rust-deps".to_owned()));
    clean_but(&s.run, &step, &[]);
    let done = next(&s.run, &w, &Said::default());
    assert_eq!(done["verdict"], "Approve", "{done}");
    let report = std::fs::read_to_string(report_path(&s.run)).unwrap();
    assert!(
        report.contains("- rust-miri: not needed: no audited Rust file holds `unsafe`"),
        "{report}"
    );
    assert!(
        report.contains("- rust-security: ran, 0 finding(s)"),
        "{report}"
    );
}

#[test]
fn dimensions_that_ran_end_clean_and_the_report_and_record_name_each() {
    let s = scratch(&["tool.py"]);
    let w = Fake::default();
    let step = open(&s, args(None), &w);
    clean_but(&s.run, &step, &[]);
    let done = next(&s.run, &w, &Said::default());
    assert_eq!(done["verdict"], "Approve", "{done}");
    assert!(done.get("dimensionsNotRun").is_none(), "{done}");
    let report = std::fs::read_to_string(report_path(&s.run)).unwrap();
    assert!(
        report.contains("## Dimensions\n\n- architecture: ran, 0 finding(s)\n"),
        "{report}"
    );
    let record = &w.calls.borrow()[0]["record"];
    assert_eq!(record["notRun"], json!([]), "{record}");
    assert_eq!(
        record["audit"]["dimensions"][3],
        json!({"name": "test-health", "status": "ran", "findings": 0})
    );
}

#[test]
fn a_dimension_whose_agent_died_holds_warning_incomplete_and_a_resume_hands_out_only_it() {
    let s = scratch(&["tool.py"]);
    let w = Fake::default();
    let step = open(&s, args(None), &w);
    clean_but(&s.run, &step, &["dimension-1-architecture"]);
    let dead = ["dimension-1-architecture".to_owned()];
    let gone = Said {
        abandoned: &dead,
        ..Said::default()
    };
    let done = next(&s.run, &w, &gone);
    assert_eq!(done["verdict"], "Warning (INCOMPLETE)", "{done}");
    assert_eq!(
        done["dimensionsNotRun"],
        json!(["architecture: NOT RUN (its agent was abandoned at its deadline)"])
    );
    assert!(done["resume"].is_string(), "{done}");
    let report = std::fs::read_to_string(report_path(&s.run)).unwrap();
    assert!(report.contains("an Approve is held at Warning"), "{report}");
    let record = w.calls.borrow()[0]["record"].clone();
    assert_eq!(
        record["notRun"],
        json!(["audit:dimension:architecture"]),
        "{record}"
    );
    let again = next(&s.run, &w, &RESUME);
    assert_eq!(ids(&again), ["dimension-2-architecture"], "{again}");
    answer(&s.run, "dimension-2-architecture", &seen(&[]));
    let last = next(&s.run, &w, &Said::default());
    assert_eq!(last["verdict"], "Approve", "{last}");
}

#[test]
fn an_answer_with_blank_evidence_is_refused_and_asked_again() {
    let s = scratch(&["tool.py"]);
    let w = Fake::default();
    let step = open(&s, args(None), &w);
    clean_but(&s.run, &step, &["dimension-1-dead-code"]);
    let blank = json!({"lens": "d", "findings": [], "evidence": "  "});
    answer(&s.run, "dimension-1-dead-code", &blank);
    let again = next(&s.run, &w, &Said::default());
    assert_eq!(ids(&again), ["dimension-1-dead-code"], "{again}");
    let t = state(&s)
        .tasks
        .into_iter()
        .find(|t| t.id == "dimension-1-dead-code")
        .unwrap();
    assert!(t.error.unwrap().contains("Evidence: line with content"));
}

#[test]
fn a_dimension_that_said_it_could_not_run_is_not_run_in_its_own_words() {
    let s = scratch(&["tool.py"]);
    let w = Fake::default();
    let step = open(&s, args(None), &w);
    clean_but(&s.run, &step, &["dimension-1-test-health"]);
    let blocked = json!({"lens": "d", "findings": [], "evidence": "Evidence: none",
        "blocked": {"couldNotLook": true, "what": "no test runner"}});
    answer(&s.run, "dimension-1-test-health", &blocked);
    let done = next(&s.run, &w, &Said::default());
    assert_eq!(
        done["dimensionsNotRun"],
        json!(["test-health: NOT RUN (it said it could not run: no test runner)"]),
        "{done}"
    );
    assert_eq!(done["verdict"], "Warning");
    let report = std::fs::read_to_string(report_path(&s.run)).unwrap();
    assert!(report.contains("an Approve is held at Warning"), "{report}");
    assert!(!report.contains("resume hands out"), "{report}");
    let again = crate::step::submit(&s.run, None, &RESUME, &w);
    assert!(
        matches!(again, Err(crate::AuditError::Done(_))),
        "{again:?}"
    );
    assert_eq!(
        w.calls.borrow().len(),
        1,
        "resume must not file another pass"
    );
}

#[test]
fn resuming_an_abandoned_dimension_does_not_repeat_an_unavailable_tool() {
    let s = scratch(&["tool.py"]);
    let w = Fake::default();
    let step = open(&s, args(None), &w);
    clean_but(
        &s.run,
        &step,
        &["dimension-1-test-health", "dimension-1-architecture"],
    );
    answer(
        &s.run,
        "dimension-1-test-health",
        &json!({
            "lens": "d", "findings": [], "evidence": "Evidence: no runner",
            "blocked": {"couldNotLook": true, "what": "no test runner"}
        }),
    );
    let dead = ["dimension-1-architecture".to_owned()];
    let done = next(
        &s.run,
        &w,
        &Said {
            abandoned: &dead,
            ..Said::default()
        },
    );
    assert_eq!(done["verdict"], "Warning (INCOMPLETE)");
    let again = next(&s.run, &w, &RESUME);
    assert_eq!(ids(&again), ["dimension-2-architecture"], "{again}");
    answer(&s.run, "dimension-2-architecture", &seen(&[]));
    let done = next(&s.run, &w, &Said::default());
    assert_eq!(done["verdict"], "Warning");
    assert_eq!(
        w.calls.borrow().last().unwrap()["record"]["notRun"],
        json!(["audit:dimension:test-health"])
    );
}

#[test]
fn a_dimensions_medium_finding_is_verified_under_its_files_profile_naming_the_dimension() {
    let s = scratch(&["tool.py"]);
    let w = Fake::default();
    let step = open(&s, args(None), &w);
    clean_but(&s.run, &step, &["dimension-1-architecture"]);
    let f = finding("Medium", "tool.py");
    answer(&s.run, "dimension-1-architecture", &seen(&[f]));
    let verify = next(&s.run, &w, &Said::default());
    assert_eq!(ids(&verify), ["verify-1-0"], "{verify}");
    let st = state(&s);
    let v = st.tasks.iter().find(|t| t.id == "verify-1-0").unwrap();
    assert_eq!(
        v.kind,
        crate::kind::AuditKind::Verify {
            profile: "general".into(),
            findings: vec![0]
        }
    );
    let pool = crate::pool::pool(&st.seeds, &st.tasks, &st.scout);
    assert_eq!(pool[0].finding["source"], "architecture");
}

#[test]
fn an_unused_crate_candidate_at_low_goes_to_a_verifier_told_to_refute_it() {
    let s = rust(
        "pub fn f() {}\n",
        "[package]\nname = \"p\"\npublish = false\n",
    );
    let w = Fake::default();
    let step = open(&s, args(None), &w);
    clean_but(&s.run, &step, &["dimension-1-rust-unused-crates"]);
    let mut candidate = finding("Low", "Cargo.toml");
    candidate["title"] = json!("unused-dep: serde in p");
    answer(
        &s.run,
        "dimension-1-rust-unused-crates",
        &seen(&[candidate]),
    );
    let verify = next(&s.run, &w, &Said::default());
    assert_eq!(ids(&verify), ["verify-1-0"], "{verify}");
    let st = state(&s);
    let v = st.tasks.iter().find(|t| t.id == "verify-1-0").unwrap();
    assert!(v.prompt.contains("UNUSED-CRATE CANDIDATES"), "{}", v.prompt);
    assert!(matches!(&v.kind, crate::kind::AuditKind::Verify { profile, .. } if profile == "rust"));
}

#[test]
fn every_rust_dimension_turned_off_is_named_skipped_the_completeness_ones_too() {
    let s = rust(
        "pub fn f() {}\n",
        "[package]\nname = \"p\"\npublish = false\n",
    );
    let w = Fake::default();
    let step = super::open(&s, args(None), &w);
    assert!(dimension_ids(&step).is_empty(), "{step}");
    clean_but(&s.run, &step, &[]);
    next(&s.run, &w, &Said::default());
    let report = std::fs::read_to_string(report_path(&s.run)).unwrap();
    let skipped = |name: &str| {
        report.contains(&format!(
            "- {name}: NOT RUN (skipped on request (`--no-dimensions`))"
        ))
    };
    for name in ["rust-tests-cov", "rust-contracts"] {
        assert!(skipped(name), "{name}: {report}");
    }
    // Each other Rust dimension is named too: Miri and semver not needed (no `unsafe`,
    // unpublished), every other one skipped.
    for name in crate::dimensions::RUST {
        if matches!(name, "rust-miri" | "rust-semver") {
            assert!(
                report.contains(&format!("- {name}: not needed")),
                "{name}: {report}"
            );
        } else {
            assert!(skipped(name), "{name}: {report}");
        }
    }
}

#[test]
fn dimensions_turned_off_are_each_named_skipped_and_cap_nothing() {
    let s = scratch(&["tool.py"]);
    let w = Fake::default();
    let step = super::open(&s, args(None), &w);
    assert!(dimension_ids(&step).is_empty(), "{step}");
    clean_but(&s.run, &step, &[]);
    let done = next(&s.run, &w, &Said::default());
    assert_eq!(done["verdict"], "Approve", "{done}");
    let report = std::fs::read_to_string(report_path(&s.run)).unwrap();
    assert!(
        report.contains("- duplication: NOT RUN (skipped on request (`--no-dimensions`))"),
        "{report}"
    );
    assert!(
        !report.contains("an Approve is held at Warning"),
        "{report}"
    );
}
