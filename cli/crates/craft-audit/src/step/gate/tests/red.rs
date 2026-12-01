//! A red gate ends the audit Block before any lens: each lens it kept from running is named, its
//! tool seeds are dropped — no verifier starts over them — and no resume runs a lens over it.

use serde_json::{Value, json};

use super::{NIX, nix, open, read, record, semgrep, tool};
use crate::step::tests::{Fake, RESUME, ids, scratch};
use crate::step::{report_path, status, submit, unread_path};

/// statix reporting a lint on line 1 of `a.nix`: a seed a red gate must not keep.
const STATIX: &str = r#"case "$*" in *"-- a.nix") ;; *) exit 0 ;; esac
printf '%s' '{"file":"a.nix","report":[{"note":"Empty pattern","code":10,"severity":"Warn","diagnostics":[{"at":{"from":{"line":1,"column":1}},"message":"Found empty pattern"}]}]}'; exit 1"#;

/// Every `audit:gate-red:<profile>:<lens>` a red gate's record names for the run in `s`: one per
/// lens of each profile's jobs, in job order.
fn gate_red(s: &crate::step::tests::Scratch) -> Vec<String> {
    let state = crate::state::load(&s.run).unwrap();
    let mut out: Vec<String> = Vec::new();
    for j in crate::plan::jobs(&state.scout, &crate::scout::profiles().unwrap()) {
        let named = format!("audit:gate-red:{}:{}", j.profile, j.lens);
        if !out.contains(&named) {
            out.push(named);
        }
    }
    out
}

/// A red gate's record: Block, the gate failed, each lens it kept from running named, and no
/// finding.
fn red_record(s: &crate::step::tests::Scratch, profile: &str) {
    let rec = record(s);
    assert_eq!(rec["verdict"], "Block");
    assert_eq!(rec["gate"]["status"], "fail", "{rec}");
    assert_eq!(rec["gate"]["tracks"][0]["profile"], profile);
    assert_eq!(
        rec["findings"]["total"], 0,
        "a red gate's seeds are no finding: {rec}"
    );
    // These starts run no dimension (`--no-dimensions`), named before the lenses.
    let expected: Vec<String> = std::iter::once("audit:dimensions-skipped".to_owned())
        .chain(gate_red(s))
        .collect();
    assert!(
        expected.iter().any(|n| n.contains(":general:")),
        "{expected:?}"
    );
    assert_eq!(rec["notRun"], json!(expected), "{rec}");
}

#[test]
fn a_red_gate_blocks_before_any_lens_names_each_lens_not_run_and_no_resume_runs_one() {
    let (s, tools) = (scratch(&NIX), tempfile::tempdir().unwrap());
    nix(
        tools.path(),
        "echo 'error: attribute x missing' >&2; exit 1",
        STATIX,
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
    assert_eq!(status(&s.run).unwrap()["line"], done["line"]);
    assert!(done.get("unread").is_none() && done.get("resume").is_none());
    assert!(!unread_path(&s.run).exists());
    let report = read(&report_path(&s.run));
    for said in [
        "**Block**\n\n⛔ Block — mechanical gate is red (nix). Fix the gate and start a new audit",
        "- Lenses of nix NOT RUN (gate red): ",
        "- Lenses of general NOT RUN (gate red): ",
        "## Gate\n\n- **nix**: FAIL",
        "  - Failed: nix flake check: error: attribute x missing",
    ] {
        assert!(report.contains(said), "{said}\n{report}");
    }
    assert!(crate::state::load(&s.run).unwrap().seeds.is_empty());
    red_record(&s, "nix");
    let again = submit(&s.run, None, &RESUME, &Fake::default()).unwrap_err();
    assert!(matches!(again, crate::AuditError::GateRed(_)), "{again}");
    assert_eq!(read(&tools.path().join("nix.log")).lines().count(), 1);
}

#[test]
fn a_red_rust_gate_starts_no_verifier_over_the_medium_seed_it_found() {
    let (s, tools) = (
        scratch(&["Cargo.toml", "src/a.rs", ".semgrep/rules.yml", "tool.py"]),
        tempfile::tempdir().unwrap(),
    );
    std::fs::write(s.repo.join("Cargo.toml"), "[package]\nname = \"a\"\n").unwrap();
    let manifest = s.repo.canonicalize().unwrap().join("Cargo.toml");
    let red: Value = json!({"reason": "compiler-message", "manifest_path": manifest,
        "message": {"level": "error", "code": {"code": "E0425"}, "message": "cannot find value `y`",
            "spans": [{"is_primary": true, "file_name": "src/a.rs", "line_start": 1}]}});
    tool(
        tools.path(),
        "cargo",
        &format!("printf '%s\\n' '{red}'; exit 101"),
    );
    semgrep(tools.path());
    let done = open(&s, tools.path());
    assert_eq!(
        (done["done"].clone(), done["verdict"].clone()),
        (json!(true), json!("Block")),
        "{done}"
    );
    assert!(ids(&done).is_empty(), "no verifier over a Block: {done}");
    let state = crate::state::load(&s.run).unwrap();
    assert_eq!(state.gate.tracks[0].seeds, 1, "{:?}", state.gate);
    assert!(state.seeds.is_empty(), "{:?}", state.seeds);
    red_record(&s, "rust");
}
