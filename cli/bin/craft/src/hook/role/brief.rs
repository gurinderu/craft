//! What a subagent's brief asks, as far as the hook can tell, and so which of the subagent lines
//! (`super::text::subagent_lines`) it hears (realm @nick/craft, nodes #288, #854).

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

/// What a subagent's brief asks, read from its text: only the line an entry skill has its launcher
/// paste verbatim ("Fix only:", "Review only:") decides; any other brief is not known — a fixer's
/// brief names the PR or the review it works as a reviewer's does, and a reviewer's that asks it to
/// report findings reads as a fixer's.
pub fn brief_of(prompt: &str) -> Brief {
    match (
        prompt.contains("Fix only:"),
        prompt.contains("Review only:"),
    ) {
        (true, false) => Brief::Fix,
        (false, true) => Brief::Review,
        (true, true) | (false, false) => Brief::Either,
    }
}

#[cfg(test)]
#[path = "brief_tests.rs"]
mod tests;
