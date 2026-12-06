//! Each process a round ran, as the run's task ledger keeps it (`craft_step::ledger`; realm
//! @nick/craft, nodes #892, #904): its task, the host and the model asked for, the models the
//! host said answered, and the tokens and price the host said it spent — none said is unknown,
//! never zero. A process that gave no answer keeps what its host said it spent, since it spent
//! it; any other failure said no spend this driver can read, so its tokens are unknown.

use craft_agent::{AgentError, AgentReply, Spent};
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

/// What a process said of itself: the models its host said answered and what it spent.
#[derive(Debug, Default)]
pub(crate) struct Said {
    models: Vec<String>,
    spent: Spent,
}

impl Said {
    /// From its reply, or from a failure that kept its spend: no answer, whose spend the host
    /// still said.
    pub(crate) fn of(reply: &Result<AgentReply, AgentError>) -> Self {
        match reply {
            Ok(r) => Self {
                models: r
                    .identity
                    .as_ref()
                    .map(|i| i.models.clone())
                    .unwrap_or_default(),
                spent: Spent {
                    usage: r.usage,
                    cost_usd: r.cost_usd,
                },
            },
            Err(AgentError::NoAnswer { spent, .. }) => Self {
                models: Vec::new(),
                spent: *spent,
            },
            Err(_) => Self::default(),
        }
    }
}

/// The `attempt` line of `task`'s process, run on `model` (`None`, the host's default) by `host`,
/// what it `said` of itself.
pub(crate) fn attempt(
    task: &Task,
    (host, model): (&Host, Option<&str>),
    said: &Said,
    outcome: &Outcome,
) -> Option<Line> {
    let got = got(outcome)?;
    Some(Line::Attempt(Attempt {
        id: task.id.clone(),
        label: task.label.clone(),
        backend: backend(host).to_owned(),
        tier: task.model.clone(),
        model: model.map(str::to_owned),
        models: said.models.clone(),
        tokens: said.spent.usage.map(|u| Tokens {
            input: u.input,
            output: u.output,
            cache_read: u.cache_read,
            cache_write: u.cache_write,
            total: u.total(),
        }),
        cost_usd: said.spent.cost_usd,
        got: got.to_owned(),
        at_ms: now_ms(),
    }))
}

#[cfg(test)]
#[path = "attempt_tests.rs"]
mod tests;
