//! What the PR-reply check prints: a refusal in the form Claude Code 2.1.319 and Codex 0.167.0 both
//! honour before the command runs (realm @nick/craft, node #840), or a line for the human when the
//! check could not be made — never a refusal then (#838).

use serde_json::json;

use super::command::WAIVER;
use super::local::short;

/// The `PreToolUse` output that refuses the command, with its reason.
pub fn refusal(url: &str, head: &str, reviewed: &str) -> String {
    json!({"hookSpecificOutput": {
        "hookEventName": "PreToolUse",
        "permissionDecision": "deny",
        "permissionDecisionReason": reason(url, head, reviewed),
    }})
    .to_string()
}

/// One short paragraph: what is missing, the step that supplies it, and the human's way past it —
/// the waiver exactly where `command::recognize` reads it.
pub fn reason(url: &str, head: &str, reviewed: &str) -> String {
    format!(
        "craft: the head {} of {url} has fix commits after the review made on {}, and no craft review read them. Run a light re-review of the fix commits — the craft:review workflow {{ base: \"{reviewed}\", delta: true, fullEvery: 0, depth: \"light\" }}, or on another host `craft review run --backend codex|pi|opencode --base {reviewed} --delta --full-every 0 --depth light`, chained to the branch's last craft round so the findings it left open are judged again (no `fresh`) — on a clean tree (commit or stash first: a run over uncommitted changes does not count), then repeat this command. If the human explicitly waived the re-review, repeat it with {WAIVER} at the start of the simple command that runs `gh`, in front of `gh` or of its wrapper (`cd x && {WAIVER} gh pr comment …`, `cd x && {WAIVER} timeout 30 gh pr comment …`), or exported before it (`export {WAIVER}; cd x && gh pr comment …`).",
        short(head),
        short(reviewed),
    )
}

/// The line for the human when the check could not be made, and why.
pub fn not_checked(why: &str) -> String {
    json!({"systemMessage": format!(
        "craft: could not check this PR reply for a re-review of its fix commits: {why}."
    )})
    .to_string()
}

#[cfg(test)]
#[path = "said_tests.rs"]
mod tests;
