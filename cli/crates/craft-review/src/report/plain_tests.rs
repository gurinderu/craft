//! What agents, records and hosts wrote reaches the report plain in each section that renders it:
//! the seam pass, unit mode, the extra lenses and the memory line (realm @nick/craft, node #858).

use serde_json::json;

use super::markdown;
use crate::extra::{ExitNote, Failed, How};
use crate::state::{RunState, STATE_VERSION};
use crate::units::seam::SetAside;

fn esc(t: &str) -> String {
    format!("\u{1b}]52;c;cHduZWQ=\u{7}{t}\u{1b}[2J\u{1b}]0;x\u{7}")
}

fn clean(out: &str) {
    assert!(!out.contains('\u{1b}') && !out.contains('\u{7}'), "{out:?}");
}

fn state() -> RunState {
    serde_json::from_value(json!({
        "version": STATE_VERSION,
        "context": {"repo": "/r", "base": "origin/main", "spec": "", "craftRoot": null, "craftVersion": null},
        "diff": {"base": "origin/main", "mergeBase": "abc", "head": "def", "dirty": false,
                 "files": ["src/lib.rs"], "stat": "", "log": ""},
        "tracks": [], "uncovered": [], "light": false, "phase": "done", "tasks": [],
        "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
        "findings": [], "settled": [], "notes": [], "notRun": []
    }))
    .unwrap()
}

#[test]
fn what_the_seam_pass_set_aside_is_listed_plain() {
    let s = SetAside {
        action: esc("drop"),
        lens: esc("contracts"),
        title: esc("a bug"),
        file: esc("a.rs"),
        line: 2,
        severity: esc("Low"),
        why: esc("premise false"),
    };
    let out = crate::units::seam::section(std::iter::once(&s));
    assert!(
        out.ends_with("- drop · Low · `a.rs:2` · contracts · a bug — premise false"),
        "{out}"
    );
    clean(&out);
}

#[test]
fn a_unit_mode_notice_is_plain() {
    let mut s = state();
    s.units.notices = vec![esc("unit mode is off for nix")];
    let out = crate::units::section(&s.units);
    assert!(out.contains("⚠️ unit mode is off for nix\n"), "{out}");
    clean(&out);
}

#[test]
fn an_extra_lens_that_failed_is_listed_plain() {
    let mut s = state();
    s.extra.how = How::Named;
    s.extra.reached = true;
    s.extra.agents = vec!["sec".into()];
    s.extra.failed = vec![Failed {
        agent: esc("sec"),
        why: esc("no answer"),
    }];
    let out = crate::extra::section(&s);
    assert!(
        out.contains("- ⚠️ coverage gap: sec -- no answer; its review did not happen."),
        "{out}"
    );
    clean(&out);
    s.extra.exit = Some(ExitNote {
        reason: esc("empty diff"),
        needed: false,
    });
    let out = crate::extra::section(&s);
    assert!(out.contains("Not needed (empty diff)"), "{out}");
    clean(&out);
    s.extra.how = How::Discovered;
    let out = crate::extra::section(&s);
    assert!(out.contains("Discovery did not run (empty diff)."), "{out}");
    clean(&out);
    s.extra = crate::extra::Extra {
        how: How::Discovered,
        reached: true,
        discovery: esc("no agent reviews"),
        ..crate::extra::Extra::default()
    };
    let out = crate::extra::section(&s);
    assert!(
        out.contains("No repo reviewer found: no agent reviews"),
        "{out}"
    );
    clean(&out);
    s.extra.failed = vec![Failed {
        agent: esc("found"),
        why: esc("timed out"),
    }];
    let out = crate::extra::section(&s);
    assert!(
        out.contains(
            "- found could not run: timed out (discovered, not named, so no coverage gap)."
        ),
        "{out}"
    );
    clean(&out);
}

#[test]
fn the_memory_line_is_plain() {
    let mut s = state();
    s.memory.source.source = "none".into();
    s.memory.source.why = esc("the launcher asked for none");
    let out = markdown(&s, "Approve");
    assert!(
        out.contains("## Memory\n- memory: none — the launcher asked for none"),
        "{out}"
    );
    clean(&out);
}

/// Why the outside-the-diff sign was not applied is said beside what was posted, plain.
#[test]
fn the_sorting_note_beside_the_pr_comments_is_plain() {
    let mut s = state();
    s.publish.sorting = Some(crate::publish::Sorting {
        note: esc("git printed non-UTF-8 output"),
        ..crate::publish::Sorting::default()
    });
    let out = markdown(&s, "Approve");
    assert!(
        out.contains("not posted yet\n- ⚠️ git printed non-UTF-8 output\n"),
        "{out}"
    );
    clean(&out);
}

/// The answer's memory part lists what the decisions and the rules did right under the memory
/// line, whatever the recall's why holds — an escape or a bidi mark there never drops them — and
/// each note plain.
#[test]
fn the_memory_part_keeps_what_the_records_did_under_its_line_plain() {
    let mut s = state();
    s.memory.source.source = "none".into();
    s.memory.source.why = format!("{} \u{200e}none asked", esc("recall"));
    s.notes = vec![
        "a note of its own".into(),
        format!("prior decisions: 2 given, {}", esc("1 set aside")),
        "project rules: 1 given".into(),
    ];
    let out = super::memory_sections(&s);
    assert!(
        out.contains(
            "## Memory\n- memory: none — recall none asked\n- prior decisions: 2 given, 1 set aside\n- project rules: 1 given\n"
        ),
        "{out}"
    );
    assert!(!out.contains("a note of its own"), "{out}");
    clean(&out);
}

/// The report the run writes is plain whatever part carried an escape — a changed file's path,
/// shown with every control spelled (realm @nick/craft, node #884), and a gate tool's verbatim
/// title, which no field-level cleaning reaches — and so is the file of the findings held apart.
#[test]
fn the_report_and_the_held_findings_are_written_plain() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = state();
    s.uncovered = vec![esc("Makefile")];
    s.diff.files = vec!["src/lib.rs".into(), esc("Makefile")];
    s.settled = vec![
        json!({"severity": "Low", "tier": "confirmed", "file": "a.rs", "line": 1,
               "title": esc("unused import"), "source": "tool:clippy"}),
        json!({"severity": "Low", "tier": "unverified", "file": "b.rs", "line": 2,
               "title": "nit", "source": "intent"}),
    ];
    super::write(dir.path(), &s, "Approve").unwrap();
    let report = std::fs::read_to_string(crate::state::report_path(dir.path())).unwrap();
    let shown = r"\u001b]52;c;cHduZWQ=\u0007Makefile\u001b[2J\u001b]0;x\u0007";
    assert!(report.contains(&format!("\n- {shown}\n")), "{report}");
    clean(&report);
    let held = std::fs::read_to_string(super::unverified::path(dir.path())).unwrap();
    assert!(held.contains("`b.rs:2` — nit (intent)"), "{held}");
    clean(&held);
}

/// A finding's severity and the lenses that raised it are rendered plain, as its other fields are.
#[test]
fn a_finding_s_severity_and_lenses_are_plain() {
    let mut s = state();
    s.settled = vec![
        json!({"severity": esc("Low"), "tier": "confirmed", "file": "a.rs", "line": 1,
        "title": "t", "sources": [esc("intent"), "errors"]}),
    ];
    let out = markdown(&s, "Approve");
    assert!(out.contains("`a.rs:1` — t (intent, errors)"), "{out}");
    clean(&out);
}

/// The lenses the reviewer's allowed list cut are named plain.
#[test]
fn the_lenses_an_allowed_list_cut_are_named_plain() {
    let mut s = state();
    s.extra.cut = vec![esc("sec")];
    let out = crate::extra::section(&s);
    assert!(
        out.contains("Cut by the reviewer's allowed list: sec."),
        "{out}"
    );
    clean(&out);
}

/// The finished step's memory part ends with the tool finding titles: plain there, so every
/// driver that prints it — the binary's and the Workflow engine's — shows no escape (realm
/// @nick/craft, node #858).
#[test]
fn the_step_s_memory_part_holds_its_tool_titles_plain() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = state();
    s.settled = vec![
        json!({"severity": "Low", "tier": "confirmed", "file": "a.rs", "line": 1,
        "title": esc("unused import"), "source": "clippy"}),
    ];
    let step = crate::finished::step(dir.path(), &s, "Approve");
    let memory = step["memorySections"].as_str().unwrap();
    assert!(
        memory.contains("## Tool finding titles (verbatim)\n- `a.rs:1` · unused import\n"),
        "{memory}"
    );
    clean(memory);
}
