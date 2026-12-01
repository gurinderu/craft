//! `craft hook pr-reply`: the `PreToolUse` hook on the shell tool that refuses a command publishing
//! to a pull request while its head carries fix commits no craft:review run has read (realm
//! @nick/craft, node #838). A refusal, not a line: a line before a command reaches the model only
//! after it ran (#289); and only before a publication to a PR, never on `git push` (#299, point 4).
//! It speaks only where the other hooks do (the repo test and the off switch, #264); the human's
//! waiver passes; whatever stops the check is one line for the human, never a refusal. Every
//! decision is a line of the hook log (#283), `reason: pr-reply`, the decision in `kind`.

mod api;
mod command;
mod deadline;
mod github;
mod judge;
pub mod local;
mod position;
mod said;
mod store;
mod view;
mod words;

use serde_json::Value;

use super::declared;
use super::{Ctx, Harness, Run, cwd_of, fields, text_of};
use judge::Decision;
pub use judge::World;

const EVENT: &str = "PreToolUse";
/// The `reason` on every line this hook logs.
pub const REASON: &str = "pr-reply";

/// One run over the hook input `input`; `opencode` when the OpenCode plugin runs it.
pub fn run(input: &str, ctx: &Ctx, world: &dyn World, opencode: bool) -> Run {
    let fields = fields(input);
    let tool = text_of(&fields, "tool_name");
    let command = fields
        .get("tool_input")
        .and_then(|t| t.get("command"))
        .and_then(Value::as_str)
        .unwrap_or_default();
    if !(tool.is_empty() || tool == "Bash") {
        return Run::default();
    }
    let Some(publish) = command::recognize(command) else {
        return Run::default();
    };
    let who = if opencode {
        Harness::OpenCode
    } else {
        Harness::of(&fields, ctx)
    };
    let cwd = cwd_of(&fields, ctx);
    let session = text_of(&fields, "session_id");
    let base = declared::repo_test(&cwd, session, ctx, EVENT, who).because(REASON);
    if !base.spoke {
        return Run {
            stdout: String::new(),
            entry: Some(base),
        };
    }
    let decision = if publish.waived {
        None
    } else {
        Some(judge::judge(world, &cwd, &publish.target))
    };
    let kind = decision.as_ref().map_or("waived", Decision::name);
    let mut entry = base;
    entry.kind = Some(kind.to_owned());
    let stdout = match decision {
        Some(Decision::Refused {
            url,
            head,
            reviewed,
        }) => said::refusal(&url, &head, &reviewed),
        Some(Decision::NotChecked(why)) => said::not_checked(&why),
        _ => {
            return Run {
                stdout: String::new(),
                entry: Some(entry.quiet(kind)),
            };
        }
    };
    Run {
        stdout,
        entry: Some(entry),
    }
}

#[cfg(test)]
#[path = "reply_tests.rs"]
mod tests;
