//! What the hooks say in Codex (realm @nick/craft, nodes #293, #292, #854): it has neither the Skill
//! nor the Workflow tool, so it reads a skill's SKILL.md from the path its skill list gives; the
//! entry skill `craft:craft` routes it to Codex's own (#499). Its prompt text is the same for every
//! kind of request.

use super::brief::Brief;
use super::text::{entry, entry_at_start, off, subagent_lines};

const READ: &str = "read the craft:craft skill's SKILL.md (its path is listed among your skills)";

/// The start hook's line in Codex.
pub fn at_start() -> String {
    entry_at_start(READ)
}

/// The prompt hook's text.
pub fn prompt() -> String {
    [entry(READ), off()].join("\n")
}

/// The one line a later prompt in another script hears.
pub fn reminder() -> String {
    entry(READ)
}

/// What a subagent hears for `brief`.
pub fn subagent(brief: Brief) -> String {
    subagent_lines(
        "read craft:addressing-findings' SKILL.md (its path is listed among your skills)",
        brief,
    )
}
