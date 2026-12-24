//! The Consumers section names the CONSUMERS lines only the seam pass read — no confined lens was
//! shown them, so none marked them per line — only when a seam pass answered; else those lines
//! are unmarked, with why. It names apart the lines shown only to lenses that did not answer.

use serde_json::{Value, json};

use super::{degraded_notes, markdown};
use crate::state::{RunState, STATE_VERSION};

const SEAM_RAN: &str = "- 1 line(s) handed to the seam pass, not marked per line: tools/z.rs:3\n";
const SEAM_DID_NOT_RUN: &str =
    "- 1 line(s) no lens marked, the seam pass did not run: tools/z.rs:3\n";

/// A finished unit-mode run (`units` the touched units, none: the mode off; `seam` the seam
/// pass's outcome, `null`: none answered) whose list names `src/a/x.rs:1`, shown to a lens, and
/// `tools/z.rs:3`, shown to none.
fn state(units: &[&str], seam: &Value) -> RunState {
    let site = |file: &str, line: u32| json!({"file": file, "line": line, "text": "t", "from": ["name search"]});
    serde_json::from_value(json!({
        "version": STATE_VERSION,
        "context": {"repo": "/r", "base": "origin/main", "spec": "", "craftRoot": null, "craftVersion": null,
                    "consumers": {"sources": ["name search"], "symbols": [{"name": "rule", "file": "src/a/lib.rs", "line": 1,
                                  "sites": [site("src/a/x.rs", 1), site("tools/z.rs", 3)]}]}},
        "diff": {"base": "origin/main", "mergeBase": "abc", "head": "def", "dirty": false,
                 "files": ["src/a/lib.rs"], "stat": "", "log": ""},
        "tracks": [], "light": false, "phase": "done", "tasks": [],
        "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {},
                   "consumersMarked": ["src/a/x.rs:1"], "consumersShown": ["src/a/x.rs:1"]},
        "units": {"asked": true, "tracks": [{"profile": "rust", "slices": [], "units": units, "seam": seam}]},
        "findings": [], "settled": [], "notes": [], "notRun": []
    }))
    .unwrap()
}

/// A report line as a degraded note words it.
fn note(line: &str) -> String {
    line.trim_start_matches("- ").trim_end().to_owned()
}

fn answered() -> Value {
    json!({"findings": 0, "answered": 0, "dispositions": {"confirm": 0, "drop": 0, "convert": 0}, "setAside": []})
}

#[test]
fn a_line_only_the_seam_pass_read_is_named_as_not_marked_per_line() {
    let report = markdown(&state(&["src/a"], &answered()), "Approve");
    assert!(report.contains(SEAM_RAN), "{report}");
    assert!(!report.contains("seam pass did not run"), "{report}");
}

#[test]
fn without_a_seam_pass_no_line_is_said_to_be_handed_to_it() {
    let report = markdown(&state(&[], &Value::Null), "Approve");
    assert!(!report.contains("seam pass"), "{report}");
}

#[test]
fn a_line_left_to_a_seam_pass_that_never_answered_is_unmarked_and_says_why() {
    let s = state(&["src/a"], &Value::Null);
    let report = markdown(&s, "Approve");
    assert!(report.contains(SEAM_DID_NOT_RUN), "{report}");
    assert!(!report.contains("handed to the seam pass"), "{report}");
    let notes = degraded_notes(&s);
    assert!(notes.contains(&note(SEAM_DID_NOT_RUN)), "{notes:?}");
}

/// `state` with a second unit track of `profile` whose seam pass did not answer.
fn with_dead_seam(mut s: RunState, profile: &str) -> RunState {
    let mut other = s.units.tracks[0].clone();
    other.profile = profile.into();
    other.seam = None;
    s.units.tracks.push(other);
    s
}

#[test]
fn only_the_lines_own_track_s_seam_pass_counts() {
    let s = with_dead_seam(state(&["src/a"], &answered()), "nix");
    let report = markdown(&s, "Approve");
    assert!(report.contains(SEAM_RAN), "{report}");
    assert!(!report.contains("seam pass did not run"), "{report}");
    assert!(degraded_notes(&s).is_empty(), "{:?}", degraded_notes(&s));
    // The other way round: the nix track's seam pass answered, the rust one's did not.
    let mut s = with_dead_seam(state(&["src/a"], &answered()), "rust");
    s.units.tracks[0].profile = "nix".into();
    let report = markdown(&s, "Approve");
    assert!(report.contains(SEAM_DID_NOT_RUN), "{report}");
}

#[test]
fn a_line_shown_only_to_lenses_that_did_not_answer_is_named_apart() {
    let mut s = state(&[], &Value::Null);
    s.rounds.consumers_shown.push("tools/z.rs:3".into());
    s.rounds.consumers_unanswered.push("tools/z.rs:3".into());
    let line = "- 1 line(s) shown only to lenses that did not answer: tools/z.rs:3\n";
    let report = markdown(&s, "Approve");
    assert!(report.contains(line), "{report}");
    assert!(
        degraded_notes(&s).contains(&note(line)),
        "{:?}",
        degraded_notes(&s)
    );
}

#[test]
fn a_gate_whose_changed_lines_could_not_be_read_is_a_degraded_note() {
    let mut s = state(&[], &Value::Null);
    s.gate.unread_lines = "git printed non-UTF-8 output".into();
    let notes = degraded_notes(&s);
    assert!(
        notes.iter().any(|n| n.starts_with(
            "the gate could not read the change's lines (git printed non-UTF-8 output)"
        )),
        "{notes:?}"
    );
}

#[test]
fn a_mutants_run_that_fell_short_is_a_degraded_note() {
    let mut s = state(&[], &Value::Null);
    assert!(!degraded_notes(&s).iter().any(|n| n.contains("mutants")));
    s.gate.mutants.short =
        "mutants of the change did not run: their budget ran out after 600s before any outcome"
            .into();
    let notes = degraded_notes(&s);
    assert!(
        notes
            .iter()
            .any(|n| n.starts_with("the tests lens left to the mutants")
                && n.contains("budget ran out after 600s")),
        "{notes:?}"
    );
    let report = markdown(&s, "Warning");
    let section = report.split("## Degraded").nth(1).unwrap_or_default();
    assert!(
        section.contains("the tests lens left to the mutants"),
        "{report}"
    );
}

const CUT: &str = "- 1 line(s) cut from every lens's prompt by its budget, in the whole list's file only: tools/z.rs:3\n";

#[test]
fn outside_unit_mode_a_line_no_lens_was_shown_is_named_as_cut_not_degraded() {
    let s = state(&[], &Value::Null);
    assert!(markdown(&s, "Approve").contains(CUT));
    assert!(!degraded_notes(&s).contains(&note(CUT)));
    // No lens shown any line: no lens of the list's track ran, so nothing was cut.
    let mut none = s;
    none.rounds.consumers_shown.clear();
    assert!(!markdown(&none, "Approve").contains("cut from every lens"));
}

#[test]
fn a_line_past_the_seam_pass_s_budget_is_cut_not_handed_to_it() {
    let mut s = state(&["src/a"], &answered());
    let sym = s.context.consumers.symbols[0].clone();
    // 81 symbols, one line each, none shown to a lens: the seam pass's part holds the first 80.
    s.context.consumers.symbols = (0..=80u32)
        .map(|n| {
            let mut x = sym.clone();
            x.name = format!("s{n}");
            x.sites = vec![crate::consumers::Site {
                line: n,
                ..sym.sites[1].clone()
            }];
            x
        })
        .collect();
    let report = markdown(&s, "Approve");
    assert!(
        report.contains("- 80 line(s) handed to the seam pass"),
        "{report}"
    );
    let cut = "- 1 line(s) cut from every lens's prompt by its budget, in the whole list's file only: tools/z.rs:80\n";
    assert!(report.contains(cut), "{report}");
    // The seam pass did not answer: its 80 are unread, the 81st still cut.
    s.units.tracks[0].seam = None;
    let report = markdown(&s, "Approve");
    assert!(
        report.contains("- 80 line(s) no lens marked, the seam pass did not run"),
        "{report}"
    );
    assert!(report.contains(cut), "{report}");
}

#[test]
fn under_unit_mode_the_seam_lines_stand_though_no_lens_was_shown_a_line() {
    let mut s = state(&["src/a"], &answered());
    s.rounds.consumers_shown.clear();
    s.rounds.consumers_marked.clear();
    let report = markdown(&s, "Approve");
    assert!(
        report.contains("- 2 line(s) handed to the seam pass, not marked per line"),
        "{report}"
    );
    s.units.tracks[0].seam = None;
    let notes = degraded_notes(&s);
    assert!(
        notes
            .iter()
            .any(|n| n.starts_with("2 line(s) no lens marked, the seam pass did not run")),
        "{notes:?}"
    );
}

/// After an incomplete round whose lenses are not sent over everything again, a line of a symbol no
/// file changed since declares was owed to none of them (realm @nick/craft, node #1058).
#[test]
fn a_line_no_lens_of_a_narrowed_round_was_owed_is_not_named_as_cut() {
    for (since, named) in [("src/a/lib.rs", true), ("src/a/other.rs", false)] {
        let mut s = state(&[], &Value::Null);
        s.rounds.narrow = serde_json::from_value(json!({
            "starts": {"rust:errors": {"commit": "c", "from": "b", "round": 1, "files": [since]}},
            "touched": {"c": [since]}
        }))
        .unwrap();
        let report = markdown(&s, "Warning");
        assert_eq!(report.contains("tools/z.rs:3"), named, "{since}: {report}");
    }
}
