//! What a subagent's brief asks, as far as the hook can tell, and so which of the subagent lines
//! (`super::text::subagent_lines`) it hears (realm @nick/craft, nodes #288, #854).

use super::kind::{Kind, prompt_kind};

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

/// What a subagent's brief asks, read from its text: the line an entry skill has its launcher paste
/// verbatim ("Fix only:", "Review only:") decides; else a brief of the review class is a review; any
/// other is not known — a reviewer's brief that asks it to report findings is of the findings
/// class, so that class does not make a fixer.
pub fn brief_of(prompt: &str) -> Brief {
    match (
        prompt.contains("Fix only:"),
        prompt.contains("Review only:"),
    ) {
        (true, false) => Brief::Fix,
        (false, true) => Brief::Review,
        (false, false) if prompt_kind(prompt, None) == Some(Kind::Review) => Brief::Review,
        (true, true) | (false, false) => Brief::Either,
    }
}

#[cfg(test)]
#[path = "brief_tests.rs"]
mod tests;
