//! What the hooks say in Claude Code (realm @nick/craft, nodes #275, #288, #293, #854): one line that
//! names craft's entry skill, `craft:craft`, which routes the work to the skill, engine or tool of
//! this host; the rules themselves live in the skills, not here. A subagent hears only the line for
//! its own brief: a fixer the fix-only line, a reviewer the review-only line. The phrases Codex's
//! and OpenCode's texts share are here too (`super::text_codex`, `super::text_opencode`).

use super::declared::SWITCH_ENV;

pub fn off() -> String {
    format!(
        "craft: the repo's own roles and rules still win; to silence this, set {SWITCH_ENV}=0 or add `craft-role-hook: off` to AGENTS.md or CLAUDE.md."
    )
}

/// How a Claude Code session loads the entry skill.
const LOAD: &str = "load the craft:craft skill with the Skill tool";

/// The one line a main session hears for a request: `load` says how this host loads the entry skill.
pub fn entry(load: &str) -> String {
    format!(
        "craft: if this request is about a review, review findings, PR comments or an audit, {load} before your first tool call and follow it."
    )
}

/// The same line at a session's start, for every request of the session.
pub fn entry_at_start(load: &str) -> String {
    format!(
        "craft: whenever a request in this session is about a review, review findings, PR comments or an audit, {load} before your first tool call and follow it."
    )
}

/// What a subagent hears: the fix-only line, `load` how it loads addressing-findings, and the
/// review-only line.
pub fn subagent_lines(load: &str) -> String {
    [
        format!(
            "craft: if your brief is to fix review findings: Fix only: patch this file group of the triage plan, its verdicts as given; before your first tool call, {load} for how to fix and verify (its steps 5 and 6); report each planned fix you find wrong, with its reason, in your result; never re-triage and never write memory: your launcher decides and records it."
        ),
        "craft: if your brief is only to review: Review only: report findings only, change no code and record nothing; return each finding with its severity and file:line.".to_owned(),
        off(),
    ]
    .join("\n")
}

/// The line a subagent's report hears in a session that heard a request's text.
pub fn nudge() -> String {
    "craft: if this report completes the fixes for review findings, the re-review of the fix commits comes before any reply is posted: follow the craft:craft skill.".to_owned()
}

/// The prompt hook's text, the same for every kind of request.
pub fn prompt() -> String {
    [entry(LOAD), off()].join("\n")
}

/// The one line a later prompt in another script hears.
pub fn reminder() -> String {
    entry(LOAD)
}

/// The start hook's line.
pub fn at_start() -> String {
    entry_at_start(LOAD)
}

/// What a subagent hears.
pub fn subagent() -> String {
    subagent_lines("load the craft:addressing-findings skill with the Skill tool")
}

#[cfg(test)]
#[path = "text_tests.rs"]
mod tests;
