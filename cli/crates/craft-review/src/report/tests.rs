use serde_json::json;

use super::{markdown, verdict, verdict_line};
use crate::state::{RunState, STATE_VERSION};

/// A finished run's state over `tracks` with `uncovered` left out and nothing found.
fn state(tracks: &serde_json::Value, uncovered: &[&str]) -> RunState {
    serde_json::from_value(json!({
        "version": STATE_VERSION,
        "context": {"repo": "/r", "base": "origin/main", "spec": "", "craftRoot": null, "craftVersion": null},
        "diff": {"base": "origin/main", "mergeBase": "abc", "head": "def", "dirty": false,
                 "files": ["src/lib.rs", "a.nix", "app.py", "Makefile"], "stat": "", "log": ""},
        "tracks": tracks, "uncovered": uncovered, "light": false, "phase": "done", "tasks": [],
        "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
        "findings": [], "settled": [], "notes": [], "notRun": []
    }))
    .unwrap()
}

fn plan(lenses: &[&str]) -> serde_json::Value {
    json!({"sizeBucket": "small", "lenses": lenses, "maxRounds": 1, "verifyVotes": 1, "isLibrary": false,
           "securitySensitive": false, "intent": "", "spec": "", "churn": [], "repoRules": [],
           "surfaceDropped": [], "lightSkipped": []})
}

#[test]
fn each_profile_is_counted_and_planned_under_its_own_name() {
    let s = state(
        &json!([
            {"profile": "rust", "files": ["src/lib.rs"], "plan": plan(&["errors"]), "rounds": 1, "dry": true},
            {"profile": "nix", "files": ["a.nix"], "plan": plan(&["intent"]), "rounds": 1, "dry": true},
            {"profile": "general", "files": ["app.py"], "plan": plan(&["correctness"]), "rounds": 1, "dry": true},
        ]),
        &["Makefile"],
    );
    let v = verdict(&s);
    assert_eq!(v, "Approve", "configuration alone is no hole");
    let report = markdown(&s, &v);
    for want in [
        "4 changed file(s), 1 Rust, 1 Nix, 1 source.",
        "Plan (rust): small diff, full review, at most 1 round(s). Lenses planned: errors; ran: none.",
        "Plan (nix): small diff",
        "Plan (general): small diff",
        "## Not reviewed (no lens read them)\n\n- Makefile\n",
    ] {
        assert!(report.contains(want), "{want}: {report}");
    }
}

#[test]
fn code_no_profile_took_still_marks_the_verdict_partial_coverage() {
    let s = state(
        &json!([{"profile": "rust", "files": ["src/lib.rs"], "plan": plan(&["errors"])}]),
        &["app.py", "Makefile"],
    );
    let v = verdict(&s);
    assert_eq!(v, "Approve (PARTIAL COVERAGE)");
    assert_eq!(
        verdict_line(&s, &v),
        "Approve (PARTIAL COVERAGE) — 1 changed file(s) matched no language profile and were NOT reviewed (app.py): this verdict covers only the files its language profiles reviewed"
    );
    assert!(
        markdown(&s, &v).contains("Plan: small diff"),
        "one profile, no name"
    );
}

/// What a plan held back is named with its reason, and nothing for what it did not (realm
/// @nick/craft, node #625).
#[test]
fn the_report_names_the_lenses_and_files_held_back_with_their_reasons() {
    let mut held = plan(&["intent", "security"]);
    held["signalSkipped"] = json!(["money"]);
    held["dataSkipped"] = json!(["correctness", "errors"]);
    let mut mixed = plan(&["correctness"]);
    mixed["dataFiles"] = json!(["web/rows.csv"]);
    let s = state(
        &json!([
            {"profile": "rust", "files": ["src/lib.rs"], "plan": held},
            {"profile": "general", "files": ["app.py"], "plan": mixed},
        ]),
        &[],
    );
    let report = markdown(&s, &verdict(&s));
    for want in [
        "Held back, no diff signal for them (rust): money.\n",
        "Held back, the part is data only (read by the whole-diff lenses and security) (rust): correctness, errors.\n",
        "Kept from the per-file lenses (data, read by the whole-diff lenses and security) (general): web/rows.csv.\n",
    ] {
        assert!(report.contains(want), "{want}: {report}");
    }
    assert_eq!(report.matches("Held back").count(), 2, "{report}");
}

/// What a lens wrote of a finding — its file, its title, why, the verifier's reason — reaches the
/// report as one line each, the file's controls spelled and the rest plain: an escape a reviewed repository steered it to write never reaches
/// the terminal that shows the report (realm @nick/craft, node #858).
#[test]
fn a_finding_reaches_the_report_plain() {
    let mut s = state(&json!([]), &[]);
    let esc = |t: &str| format!("\u{1b}]52;c;cHduZWQ=\u{7}{t}\u{1b}[2J\u{1b}]0;x\u{7}");
    s.settled = vec![json!({
        "severity": "Low", "tier": "confirmed", "line": 3, "source": "intent",
        "file": esc("src/lib.rs"), "title": esc("a bug"), "why": esc("it\nbreaks"),
        "verifierReason": esc("seen"),
    })];
    let report = markdown(&s, &verdict(&s));
    // Its file as the repository spelled it, every control shown (node #884).
    let file = r"\u001b]52;c;cHduZWQ=\u0007src/lib.rs\u001b[2J\u001b]0;x\u0007";
    assert!(
        report.contains(&format!(
            "`{file}:3` — a bug (intent)\n  - Why: it breaks\n  - Verifier: seen\n"
        )),
        "{report}"
    );
    assert!(
        !report.contains('\u{1b}') && !report.contains('\u{7}'),
        "{report}"
    );
}

/// What the run noted and what did not run — an agent's or a host's words as often as craft's —
/// and what the critics said beyond their lenses reach the report plain (realm @nick/craft, node
/// #858).
#[test]
fn the_notes_the_not_run_and_the_coverage_gaps_are_plain() {
    let mut s = state(&json!([]), &[]);
    let esc = |t: &str| format!("\u{1b}]52;c;cHduZWQ=\u{7}{t}\u{1b}[2J\u{1b}]0;x\u{7}");
    s.notes = vec![esc("a note")];
    s.not_run = vec![esc("lens x failed: it\nbroke")];
    s.critic.notes = vec![esc("a gap"), esc("another")];
    let report = markdown(&s, &verdict(&s));
    for want in [
        "\n- a note\n",
        "\n- lens x failed: it broke\n",
        "## Coverage gaps\n\na gap · another\n",
    ] {
        assert!(report.contains(want), "{want:?} in {report}");
    }
    assert!(
        !report.contains('\u{1b}') && !report.contains('\u{7}'),
        "{report}"
    );
}

/// A change of nothing to review whose runbook the signal could not read: the held exit's line
/// names the gap, and the verdict line says it once (realm @nick/craft, node #934).
#[test]
fn a_held_exit_over_an_unreadable_runbook_says_its_gap_once() {
    let mut s = state(&json!([]), &[]);
    let gap = crate::gaps::runbook_unread("ops.md", "reached through a link");
    let exit = crate::coverage::Exit {
        verdict: crate::coverage::NOTHING_TO_REVIEW.into(),
        line: "✅ Approve (NOTHING TO REVIEW) — x".into(),
        not_run: None,
        listed: Some("l".into()),
    };
    s.exit = crate::coverage::held(Some(exit), std::slice::from_ref(&gap));
    s.capped = vec![gap];
    let v = verdict(&s);
    assert_eq!(v, crate::coverage::NOTHING_TO_REVIEW_HELD);
    let line = verdict_line(&s, &v);
    assert_eq!(
        line.matches("ops.md could not be read").count(),
        1,
        "{line}"
    );
    assert_eq!(line.matches("never Approve").count(), 1, "{line}");
}

/// Strict mode blocks on a confirmed maintainability finding spelled exactly Medium or above, and on
/// no other Medium.
#[test]
fn strict_mode_escalates_a_confirmed_maintainability_finding_alone() {
    for (strict, source, severity, tier, want) in [
        (true, "maintainability", "Medium", "confirmed", "Block"),
        (true, "errors", "Medium", "confirmed", "Warning"),
        (true, "maintainability", "medium", "confirmed", "Warning"),
        (true, "maintainability", "Low", "confirmed", "Approve"),
        (true, "maintainability", "Medium", "suspected", "Approve"),
        (false, "maintainability", "Medium", "confirmed", "Warning"),
        (false, "errors", "HIGH", "confirmed", "Block"),
    ] {
        let mut s = state(&json!([]), &[]);
        s.context.strict = strict;
        s.settled = vec![json!({"source": source, "severity": severity, "tier": tier})];
        assert_eq!(
            verdict(&s),
            want,
            "strict {strict}, {source} {severity} {tier}"
        );
    }
}
