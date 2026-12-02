//! What the hooks say in Claude Code (realm @nick/craft, nodes #275, #288, #293, #854): one line that
//! names craft's entry skill, `craft:craft`, which routes the work to the skill, engine or tool of
//! this host; the rules themselves live in the skills, not here. A subagent hears the line for its
//! brief where the hook can tell it ([`Brief`]): a reviewer only the review-only line, a fixer only
//! the fix-only line; where it cannot, both, each conditional on the brief. The phrases Codex's and
//! OpenCode's texts share are here too (`super::text_codex`, `super::text_opencode`).

use super::declared::SWITCH_ENV;

pub fn off() -> String {
    format!(
        "craft: the repo's own roles and rules still win; to silence this, set {SWITCH_ENV}=0 or add `craft-role-hook: off` to AGENTS.md or CLAUDE.md."
    )
}

/// How a Claude Code session loads the entry skill.
const LOAD: &str = "load the craft:craft skill with the Skill tool";

/// The one line a main session hears for a request, and for every later one of the session: it is
/// said once per context (`super::remind`). `load` says how this host loads the entry skill.
pub fn entry(load: &str) -> String {
    format!(
        "craft: if this or any later request in this session is about a review, review findings, PR comments or an audit, {load} before your first tool call and follow it."
    )
}

/// The same line at a session's start, for every request of the session.
pub fn entry_at_start(load: &str) -> String {
    format!(
        "craft: whenever a request in this session is about a review, review findings, PR comments or an audit, {load} before your first tool call and follow it."
    )
}

/// What a subagent's brief is, as far as the hook can tell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Brief {
    /// Fixing, triaging or replying to review findings.
    Fix,
    /// Only reviewing.
    Review,
    /// Not known: the subagent hears both lines, each conditional on its brief.
    Either,
}

/// The fix-only line, `load` how the subagent loads addressing-findings.
fn fix_line(load: &str) -> String {
    format!(
        "craft: if your brief is to fix, triage or reply to review findings: Fix only: patch this file group of the triage plan, its verdicts as given; before your first tool call, {load} for how to fix and verify (its steps 5 and 6); report each planned fix you find wrong, with its reason, in your result; never re-triage and never write memory: your launcher decides and records it. A brief to triage or draft replies: report back to the main session and stop; replies are posted by the main session on the user's OK."
    )
}

const REVIEW_LINE: &str = "craft: if your brief is only to review: Review only: report findings only, change no code and record nothing; return each finding with its severity and file:line.";

/// What a subagent hears for `brief`: its line (both when it is not known), then the off switch;
/// `load` how it loads addressing-findings.
pub fn subagent_lines(load: &str, brief: Brief) -> String {
    let mut lines = Vec::with_capacity(3);
    if brief != Brief::Review {
        lines.push(fix_line(load));
    }
    if brief != Brief::Fix {
        lines.push(REVIEW_LINE.to_owned());
    }
    lines.push(off());
    lines.join("\n")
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

/// What a subagent hears for `brief`.
pub fn subagent(brief: Brief) -> String {
    subagent_lines(
        "load the craft:addressing-findings skill with the Skill tool",
        brief,
    )
}

#[cfg(test)]
#[path = "text_tests.rs"]
mod tests;
