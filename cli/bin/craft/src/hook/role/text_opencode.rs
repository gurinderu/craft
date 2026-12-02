//! What the work hook says in OpenCode (realm @nick/craft, nodes #288, #854): the same one line as
//! the Claude Code text, in OpenCode's words — skills load with its skill tool by name, and the
//! entry skill `craft` routes the work to the plugin's tools and skills.

use super::brief::Brief;
use super::text::{entry, off, subagent_lines};

const LOAD: &str = "load the craft skill with the skill tool";

/// The text for a main session's request, the same for every kind.
pub fn prompt() -> String {
    [entry(LOAD), off()].join("\n")
}

/// The one line a later request in another script hears.
pub fn reminder() -> String {
    entry(LOAD)
}

/// What a subagent session hears on its first message, for `brief`.
pub fn subagent(brief: Brief) -> String {
    subagent_lines(
        "load the addressing-findings skill with the skill tool",
        brief,
    )
}
