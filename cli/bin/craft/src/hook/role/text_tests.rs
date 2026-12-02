//! Every host's hook text names craft's entry skill and carries no rule of its own: the rules live in
//! the skills (realm @nick/craft, node #854).

use super::super::{text_codex, text_opencode};
use super::*;

/// Words of the rules the hooks once carried, which now live in the skills.
const RULE_WORDS: [&str; 16] = [
    "craft:review",
    "craft:triage-findings",
    "craft:memory",
    "craft:codex-review",
    "Workflow",
    "triage-findings",
    "recall",
    "prior-decisions",
    "priorDecisions",
    "prBase",
    "fresh",
    "delta",
    "Medium-or-higher",
    "why:",
    "rust-review",
    "audit tool",
];

fn rule_free(text: &str) {
    for word in RULE_WORDS {
        assert!(!text.contains(word), "{word:?} in {text}");
    }
}

/// Each main-session text: the entry line, `load` its way of loading the entry skill, then the off
/// switch; the reminder is the entry line alone.
fn main_texts(prompt: &str, reminder: &str, load: &str) {
    let line = entry(load);
    assert!(line.contains(load), "{line}");
    assert_eq!(prompt, format!("{line}\n{}", off()));
    assert_eq!(reminder, line);
    rule_free(prompt);
}

#[test]
fn each_hosts_request_text_is_the_entry_line_and_the_off_switch() {
    main_texts(
        &prompt(),
        &reminder(),
        "load the craft:craft skill with the Skill tool",
    );
    main_texts(
        &text_opencode::prompt(),
        &text_opencode::reminder(),
        "load the craft skill with the skill tool",
    );
    main_texts(
        &text_codex::prompt(),
        &text_codex::reminder(),
        "read the craft:craft skill's SKILL.md (its path is listed among your skills)",
    );
}

#[test]
fn the_start_line_and_the_nudge_name_the_entry_skill_and_no_rule() {
    for (line, skill) in [
        (at_start(), "craft:craft skill with the Skill tool"),
        (text_codex::at_start(), "craft:craft skill's SKILL.md"),
        (nudge(), "the craft:craft skill"),
    ] {
        assert!(line.contains(skill), "{line}");
        assert_eq!(line.lines().count(), 1, "{line}");
        rule_free(&line);
    }
}

#[test]
fn a_subagent_hears_the_fix_only_and_the_review_only_lines_and_nothing_else() {
    for (said, load) in [
        (
            subagent(),
            "load the craft:addressing-findings skill with the Skill tool",
        ),
        (
            text_opencode::subagent(),
            "load the addressing-findings skill with the skill tool",
        ),
        (
            text_codex::subagent(),
            "read craft:addressing-findings' SKILL.md (its path is listed among your skills)",
        ),
    ] {
        let lines: Vec<&str> = said.lines().collect();
        assert_eq!(lines.len(), 3, "{said}");
        assert!(
            lines[0].starts_with("craft: if your brief is to fix review findings: Fix only: "),
            "{said}"
        );
        assert!(lines[0].contains(load), "{said}");
        assert!(
            lines[0].contains("never re-triage and never write memory"),
            "{said}"
        );
        assert_eq!(
            lines[1],
            "craft: if your brief is only to review: Review only: report findings only, change no code and record nothing; return each finding with its severity and file:line."
        );
        assert_eq!(lines[2], off());
    }
}
