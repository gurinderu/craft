//! What the hook says at the moment of work and to the subagent the work is handed to (realm
//! @nick/craft, node #288; the counter-example it answers, #287): lines at session start reach
//! neither the moment the human asks for review work nor a subagent's brief. Same repo test and
//! off switch as the start hook (#275, #264); the words follow the harness (#293).

use craft_step::claude::plugin::unprefixed;
use serde_json::{Map, Value};

use super::brief::Brief;
use super::declared::repo_root;
use super::dispatch::project_agent;
use super::entry::{Entry, event, field};
use super::heard::{NUDGE, nudged_in_session, recent_kind, said_in_session};
use super::kind::prompt_kind;
use super::remind::{REMINDER, hushed, repeat_of};
use super::word::{continuation, not_human, subagent_report};
use super::{Ctx, Harness, Run, context, cwd_of, declared, fields, text, text_codex, text_of};

// The Workflow tool's own agents start as this type: they are the loop.
const ENGINE_AGENT: &str = "workflow-subagent";
// craft's shipped agents by the names a delivery without a plugin namespace gives them.
const CRAFT_AGENTS: [&str; 8] = [
    "engine-service",
    "memory-recall",
    "nix-reviewer",
    "review-task",
    "rust-architecture-reviewer",
    "rust-miri",
    "rust-reviewer",
    "rust-security-scanner",
];

/// An agent whose brief craft itself writes (an engine's lens, a skill's dispatch), whichever name
/// its plugin is installed under.
pub fn craft_agent(agent: &str) -> bool {
    unprefixed(agent).is_some() || CRAFT_AGENTS.contains(&agent) || agent == ENGINE_AGENT
}

fn decide(fields: &Map<String, Value>, ctx: &Ctx, event: &str) -> (Entry, Harness) {
    let who = Harness::of(fields, ctx);
    let cwd = cwd_of(fields, ctx);
    (
        declared::repo_test(&cwd, text_of(fields, "session_id"), ctx, event, who),
        who,
    )
}

/// An agent's words the harness delivers as a prompt: the first subagent report in a session's
/// context that heard the prompt text, for any kind of request (one text covers every kind and the
/// session's later requests, so a findings request it hushed counts), gets one conditional line;
/// anything else is a silence logged as `not-human`. A silent repo logs nothing.
fn on_agent_words(prompt: &str, entry: Entry, ctx: &Ctx) -> Run {
    if !entry.spoke {
        return Run::default();
    }
    let session = entry.session.clone();
    let log = if subagent_report(prompt) && !session.is_empty() {
        ctx.logged()
    } else {
        Vec::new()
    };
    if said_in_session(&log, &session) && !nudged_in_session(&log, &session) {
        return Run {
            stdout: context("UserPromptSubmit", &text::nudge()),
            entry: Some(entry.because(NUDGE)),
        };
    }
    Run {
        stdout: String::new(),
        entry: Some(entry.quiet("not-human")),
    }
}

fn work_text(who: Harness) -> String {
    match who {
        Harness::Codex => text_codex::prompt(),
        Harness::ClaudeCode | Harness::OpenCode => text::prompt(),
    }
}

/// A `UserPromptSubmit` run: the repo test; a prompt of no class is a silence logged as `no-kind`,
/// an agent's words `not-human`; the text, one for every class, is said once per session until a
/// compact or clear, and a later prompt in another script hears one reminder line beside a sign of
/// PR or review work, nothing without one.
pub fn prompt(input: &str, ctx: &Ctx) -> Run {
    const EVENT: &str = "UserPromptSubmit";
    let fields = fields(input);
    // Codex also fires it inside a subagent, under the parent's session: SubagentStart spoke there.
    if text_of(&fields, "hook_event_name") != EVENT || !text_of(&fields, "agent_id").is_empty() {
        return Run::default();
    }
    let prompt = text_of(&fields, "prompt");
    let (base, who) = decide(&fields, ctx, EVENT);
    if not_human(prompt) {
        return on_agent_words(prompt, base, ctx);
    }
    let recent = if continuation(prompt) {
        recent_kind(&ctx.logged(), &base.repo, &base.session, ctx.now)
    } else {
        None
    };
    let Some(kind) = prompt_kind(prompt, recent) else {
        return Run {
            stdout: String::new(),
            entry: base.spoke.then(|| base.quiet("no-kind")),
        };
    };
    let mut entry = base.clone();
    entry.kind = Some(kind.name().to_owned());
    let repeat = if entry.spoke && !entry.session.is_empty() {
        repeat_of(&ctx.logged(), &entry.session, kind, prompt)
    } else {
        None
    };
    if repeat == Some(REMINDER) {
        let line = match who {
            Harness::Codex => text_codex::reminder(),
            Harness::ClaudeCode | Harness::OpenCode => text::reminder(),
        };
        return Run {
            stdout: context(EVENT, &line),
            entry: Some(base.because(REMINDER)),
        };
    }
    if let Some(why) = repeat {
        entry = hushed(entry, why);
    }
    Run {
        stdout: if entry.spoke {
            context(EVENT, &work_text(who))
        } else {
            String::new()
        },
        entry: Some(entry),
    }
}

/// What a Claude Code subagent's brief is: `SubagentStart` carries no brief, only the agent's type,
/// so the repo's own reviewer (as the dispatch hook knows it) is a review, any other not known.
fn brief_of_agent(fields: &Map<String, Value>, ctx: &Ctx, agent: &str) -> Brief {
    let root = repo_root(&cwd_of(fields, ctx));
    if project_agent(&root, agent).is_some_and(|(_, reviewer)| reviewer) {
        Brief::Review
    } else {
        Brief::Either
    }
}

/// A `SubagentStart` run: it speaks to the subagent only in a repo where the start hook would, in
/// a session where the prompt hook spoke, and never to craft's own agents (not logged: a review
/// run starts dozens of them). In Claude Code the repo's own reviewer hears only the review line.
pub fn subagent(input: &str, ctx: &Ctx) -> Run {
    const EVENT: &str = "SubagentStart";
    let fields = fields(input);
    let agent = text_of(&fields, "agent_type");
    let session = text_of(&fields, "session_id");
    if text_of(&fields, "hook_event_name") != EVENT || craft_agent(agent) || session.is_empty() {
        return Run::default();
    }
    let (mut entry, who) = decide(&fields, ctx, EVENT);
    entry.agent = Some(agent.to_owned());
    let heard = |e: &Value| {
        event(e) == "UserPromptSubmit"
            && field(e, "session") == Some(session)
            && e.get("spoke").and_then(Value::as_bool) == Some(true)
    };
    if !entry.spoke || !ctx.logged().iter().any(heard) {
        return Run::default();
    }
    let said = match who {
        Harness::Codex => text_codex::subagent(Brief::Either),
        Harness::ClaudeCode | Harness::OpenCode => {
            text::subagent(brief_of_agent(&fields, ctx, agent))
        }
    };
    Run {
        stdout: context(EVENT, &said),
        entry: Some(entry),
    }
}

#[cfg(test)]
#[path = "work_tests.rs"]
mod tests;
