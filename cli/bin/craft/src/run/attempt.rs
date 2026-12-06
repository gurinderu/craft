//! Each process a round ran, as the run's task ledger keeps it (`craft_step::ledger`; realm
//! @nick/craft, nodes #892, #904): its task, the host and the model asked for, the models the
//! host said answered, and the tokens and price the host said it spent — none said is unknown,
//! never zero. A failed process said no spend this driver can read, so its tokens are unknown too.

use craft_agent::AgentReply;
use craft_step::ledger::{Attempt, Line, Tokens, now_ms};

use super::HostKind;
use super::host::Host;
use super::outcome::Outcome;
use super::task::Task;

/// The host as the ledger names it: a delegated opencode task apart, its spend what the plugin read
/// from its child session (2.x) and unknown where it read none (1.x, an older plugin).
fn backend(host: &Host) -> &'static str {
    match host.kind {
        HostKind::Codex => "codex",
        HostKind::Pi => "pi",
        HostKind::OpenCode if host.delegate.is_some() => "opencode-delegated",
        HostKind::OpenCode => "opencode",
    }
}

/// How the process came back; `None`, it never started.
fn got(outcome: &Outcome) -> Option<&'static str> {
    Some(match outcome {
        Outcome::Answered | Outcome::AnsweredRefused(_) => "answered",
        Outcome::Blocked(_) => "blocked",
        Outcome::Abandoned => "abandoned",
        Outcome::Limit(_) => "limit",
        Outcome::Login(_) => "login",
        Outcome::Gone(_) => "gone",
        Outcome::Unanswered { .. } => "unanswered",
        Outcome::NotStarted => return None,
    })
}

/// The `attempt` line of `task`'s process, run on `model` (`None`, the host's default) by `host`,
/// its reply `said` when it gave one.
pub(crate) fn attempt(
    task: &Task,
    (host, model): (&Host, Option<&str>),
    said: Option<&AgentReply>,
    outcome: &Outcome,
) -> Option<Line> {
    let got = got(outcome)?;
    Some(Line::Attempt(Attempt {
        id: task.id.clone(),
        label: task.label.clone(),
        backend: backend(host).to_owned(),
        tier: task.model.clone(),
        model: model.map(str::to_owned),
        models: said
            .and_then(|r| r.identity.as_ref())
            .map(|i| i.models.clone())
            .unwrap_or_default(),
        tokens: said.and_then(|r| r.usage).map(|u| Tokens {
            input: u.input,
            output: u.output,
            cache_read: u.cache_read,
            cache_write: u.cache_write,
            total: u.total(),
        }),
        cost_usd: said.and_then(|r| r.cost_usd),
        got: got.to_owned(),
        at_ms: now_ms(),
    }))
}

#[cfg(test)]
#[path = "attempt_tests.rs"]
mod tests;
