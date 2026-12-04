//! A gate signal the review asked for and could not establish caps the verdict at Warning
//! (realm @nick/craft, node #487); a gate switched off on purpose does not. A seed tool that did
//! not answer is such a signal, and the line names the tool and why (realm @nick/craft, node #743).

use serde_json::{Value, json};

use super::{verdict, verdict_line};
use crate::gate::unanswered_tests::{BUDGET, SEMGREP_ERROR, flake_gate, rust_gate};
use crate::gate::{Gate, Status, Track};
use crate::state::{RunState, STATE_VERSION};

const CI_GREEN: &str = "CI for def1234: clippy green (checks clippy) — informs only, not a pass";

/// A finished Rust run with `settled` findings and `gate` as its gate.
fn run(settled: &[Value], gate: Gate) -> RunState {
    let mut s: RunState = serde_json::from_value(json!({
        "version": STATE_VERSION,
        "context": {"repo": "/r", "base": "origin/main", "spec": "", "craftRoot": null, "craftVersion": null},
        "diff": {"base": "origin/main", "mergeBase": "abc", "head": "def", "dirty": false,
                 "files": ["src/lib.rs"], "stat": "", "log": ""},
        "tracks": [{"profile": "rust", "files": ["src/lib.rs"]}], "uncovered": [], "light": false,
        "phase": "done", "tasks": [],
        "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
        "findings": [], "settled": settled, "notes": [], "notRun": []
    }))
    .unwrap();
    s.gate = gate;
    s
}

fn track(status: Status, provenance: &str) -> Track {
    Track {
        profile: "rust".into(),
        status,
        provenance: provenance.into(),
        ..Track::default()
    }
}

fn gated(t: Track) -> Gate {
    Gate {
        tracks: vec![t],
        ..Gate::default()
    }
}

fn confirmed(severity: &str) -> Value {
    json!({"severity": severity, "tier": "confirmed", "title": "t", "file": "src/lib.rs"})
}

#[test]
fn an_unknown_gate_with_nothing_found_is_a_warning_naming_the_gate_and_the_ci_it_saw() {
    let s = run(&[], gated(track(Status::Unknown, CI_GREEN)));
    let v = verdict(&s);
    assert_eq!(v, "Warning", "never Approve over an unknown gate");
    assert_eq!(
        verdict_line(&s, &v),
        format!("Warning — the gate was not established locally (rust: unknown); {CI_GREEN}")
    );
}

#[test]
fn an_unknown_gate_with_no_ci_read_says_no_ci_informed_it() {
    let s = run(
        &[],
        gated(track(
            Status::Unknown,
            "clippy: not run (cargo not installed)",
        )),
    );
    let v = verdict(&s);
    assert_eq!(v, "Warning");
    assert!(
        verdict_line(&s, &v).ends_with("(rust: unknown); no CI check informed it"),
        "{}",
        verdict_line(&s, &v)
    );
}

/// A seed tool the review asked for and that did not answer (realm @nick/craft, node #743): each
/// silence it can fall to leaves its track unknown, caps the verdict at Warning, and the line
/// names the tool and its reason, not the profile alone.
#[test]
fn a_seed_tool_that_did_not_answer_caps_the_verdict_and_its_line_names_it_with_why() {
    let broken = flake_gate(&[
        ("nix", "exit 0"),
        ("statix", "exit 101"),
        ("deadnix", "exit 0"),
    ]);
    for (gate, profile, said) in [
        (
            rust_gate(Some(SEMGREP_ERROR), BUDGET),
            "rust",
            "semgrep printed no JSON: Semgrep encountered an internal error",
        ),
        (rust_gate(None, BUDGET), "rust", "semgrep is not installed"),
        (broken, "nix", "statix on a.nix exited 101: no message"),
    ] {
        let s = run(&[], gate);
        let v = verdict(&s);
        assert_eq!(
            v, "Warning",
            "never Approve over a seed tool that did not answer"
        );
        assert_eq!(
            verdict_line(&s, &v),
            format!(
                "Warning — the gate was not established locally ({profile}: unknown); {said}; no CI check informed it"
            )
        );
    }
}

#[test]
fn findings_still_raise_an_unknown_gate_to_block_and_a_medium_stays_a_warning() {
    let high = run(
        &[confirmed("High")],
        gated(track(Status::Unknown, CI_GREEN)),
    );
    assert_eq!(verdict(&high), "Block");
    let medium = run(
        &[confirmed("Medium")],
        gated(track(Status::Unknown, CI_GREEN)),
    );
    assert_eq!(verdict(&medium), "Warning");
}

#[test]
fn a_gate_switched_off_or_a_refused_gate_from_keeps_its_approve() {
    let refused = Gate {
        skipped: "the launching run's gate in `/d` was not used: x".into(),
        ..Gate::default()
    };
    for gate in [Gate::not_asked(), refused] {
        let s = run(&[], gate.clone());
        let v = verdict(&s);
        assert_eq!(v, "Approve", "{gate:?}");
        assert_eq!(verdict_line(&s, &v), "Approve", "{gate:?}");
    }
}

#[test]
fn a_green_gate_approves_and_a_gate_taken_from_the_launcher_is_capped_the_same() {
    let s = run(&[], gated(track(Status::Pass, "clippy: clean")));
    assert_eq!(verdict(&s), "Approve");
    let taken = Gate {
        from: "/launcher/gate".into(),
        ..gated(track(Status::Unknown, CI_GREEN))
    };
    assert_eq!(verdict(&run(&[], taken)), "Warning");
}

#[test]
fn nothing_to_gate_is_no_unknown_signal_and_keeps_its_approve() {
    let s = run(
        &[],
        gated(track(
            Status::Nothing,
            "clippy: no Cargo package holds the changed files",
        )),
    );
    assert_eq!(verdict(&s), "Approve");
    assert_eq!(verdict_line(&s, "Approve"), "Approve");
}

/// What the gate's tools said — their provenance, a failed check, a note, a seed tool's error on
/// the verdict line — reaches the report plain (realm @nick/craft, node #858).
#[test]
fn what_the_gate_s_tools_said_is_plain_on_the_report() {
    let esc = |t: &str| format!("\u{1b}]52;c;cHduZWQ=\u{7}{t}\u{1b}[2J\u{1b}]0;x\u{7}");
    let clean = |report: &str| {
        assert!(
            !report.contains('\u{1b}') && !report.contains('\u{7}'),
            "{report:?}"
        );
    };
    let mut t = track(Status::Unknown, &esc("semgrep printed no JSON"));
    t.failed_checks = vec![esc("clippy")];
    t.notes = vec![esc("a note")];
    let s = run(&[], gated(t));
    let report = super::markdown(&s, &verdict(&s));
    let want = "- **rust**: unknown — semgrep printed no JSON\n  - Failed: clippy\n  - a note\n";
    assert!(report.contains(want), "{want:?} in {report}");
    clean(&report);
    let skipped = Gate {
        skipped: esc("no gate asked"),
        ..Gate::default()
    };
    assert_eq!(
        crate::gate::section(&skipped),
        "## Gate\n\nNot run: no gate asked.\n\n"
    );
    let said = r"printf '\033]0;x\007Semgrep \033[31mbroke\033[0m\n' >&2; exit 2";
    let s = run(&[], rust_gate(Some(said), BUDGET));
    let report = super::markdown(&s, &verdict(&s));
    assert!(
        report.contains("semgrep printed no JSON: Semgrep broke; no CI check informed it\n"),
        "{report}"
    );
    clean(&report);
}
