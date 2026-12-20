//! Each process a round ran, as the run's task ledger keeps it (`craft_step::ledger`; realm
//! @nick/craft, nodes #892, #904): its task, the host and the model asked for, the models the
//! host said answered, and the tokens and price the host said it spent — none said is unknown,
//! never zero. A process that gave no answer or failed after its host said what it spent (a
//! failed exit or an error event) keeps it; so does one refused for its request rate, an attempt
//! `refused` of its own. A failure whose host said nothing — a timeout, a spawn that failed, a
//! delegated child's failed turn, Codex — leaves its tokens unknown ([`Spent::of`]).

use std::sync::atomic::{AtomicU64, Ordering};

use craft_agent::{AgentError, AgentReply, Spent};
use craft_step::ledger::{Attempt, Launched, Line, Tokens, now_ms};

use super::HostKind;
use super::host::Host;
use super::outcome::Outcome;
use super::task::Task;

static NEXT_ATTEMPT: AtomicU64 = AtomicU64::new(1);

/// A unique attempt identifier across processes and restarts (realm @nick/craft, node #954).
pub(crate) fn next_id() -> String {
    let seq = NEXT_ATTEMPT.fetch_add(1, Ordering::Relaxed);
    format!(
        "{}-{}-{seq}-{}",
        now_ms().unwrap_or(0),
        std::process::id(),
        super::host::nonce()
    )
}

/// The host as the ledger names it: a delegated opencode task apart, its spend what the plugin read
/// from its child session (2.x) and unknown where it read none (1.x, an older plugin).
fn backend(host: &Host) -> &'static str {
    match host.kind {
        HostKind::Codex => "codex",
        HostKind::Agy => "agy",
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
    /// From its reply, or from a failure that kept its spend ([`Spent::of`]).
    pub(crate) fn of(reply: &Result<AgentReply, AgentError>) -> Self {
        Self {
            models: reply
                .as_ref()
                .ok()
                .and_then(|r| r.identity.as_ref())
                .map(|i| i.models.clone())
                .unwrap_or_default(),
            spent: Spent::of(reply),
        }
    }
}

impl From<Spent> for Said {
    fn from(spent: Spent) -> Self {
        Self {
            models: Vec::new(),
            spent,
        }
    }
}

/// How a request was placed on its host: the model it named (`None`, the host's), the host's agent
/// it ran on (`None`, a host that names none) and where its prompt's body came from — `own`,
/// craft's own agent on the host; `claude-code:<agent>`, that Claude Code agent's body in the
/// message; `bare`, none.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Placed {
    pub(crate) model: Option<String>,
    pub(crate) agent: Option<String>,
    pub(crate) body: String,
    /// How its process was run, where the host was asked what it is by the same way (OpenCode
    /// run by craft); `None` for any other.
    pub(crate) via: Option<super::identity::Via>,
}

/// The `launched` line written before `task`'s process is spawned, carrying `attempt_id` so a hard
/// stop or lost completion append leaves the attempt identifiable as an unknown spend (realm
/// @nick/craft, node #954).
pub(crate) fn launch(task: &Task, (host, placed): (&Host, &Placed), attempt_id: String) -> Line {
    Line::Launched(Launched {
        attempt_id,
        id: task.id.clone(),
        label: task.label.clone(),
        backend: backend(host).to_owned(),
        tier: task.model.clone(),
        model: placed.model.clone(),
        at_ms: now_ms(),
    })
}

/// The `attempt` line of `task`'s process, placed by `host` as `placed` says, what it `said` of
/// itself.
pub(crate) fn attempt(
    task: &Task,
    host: (&Host, &Placed),
    said: &Said,
    outcome: &Outcome,
    attempt_id: Option<String>,
) -> Option<Line> {
    Some(line(task, host, said, got(outcome)?, attempt_id))
}

/// The `attempt` line of a process of `task` refused for its request rate and asked again, with
/// what its host still said it `spent`.
pub(crate) fn refused(
    task: &Task,
    host: (&Host, &Placed),
    spent: Spent,
    attempt_id: Option<String>,
) -> Line {
    line(task, host, &Said::from(spent), "refused", attempt_id)
}

fn line(
    task: &Task,
    (host, placed): (&Host, &Placed),
    said: &Said,
    got: &str,
    attempt_id: Option<String>,
) -> Line {
    let (model, agent) = (placed.model.as_deref(), placed.agent.as_deref());
    Line::Attempt(Attempt {
        attempt_id,
        id: task.id.clone(),
        label: task.label.clone(),
        backend: backend(host).to_owned(),
        tier: task.model.clone(),
        model: model.map(str::to_owned),
        host_version: host.identity.version.clone(),
        default_model: model
            .is_none()
            .then(|| host.identity.default_for(agent, placed.via.as_ref()))
            .flatten(),
        agent: placed.agent.clone(),
        body: Some(placed.body.clone()).filter(|b| !b.is_empty()),
        models: said.models.clone(),
        // A total past what a count holds is unknown, never a clamped number (#892).
        tokens: said.spent.usage.and_then(|u| {
            Some(Tokens {
                input: u.input,
                output: u.output,
                cache_read: u.cache_read,
                cache_write: u.cache_write,
                total: u.total()?,
            })
        }),
        cost_usd: said.spent.cost_usd,
        got: got.to_owned(),
        at_ms: now_ms(),
    })
}

#[cfg(test)]
#[path = "attempt_tests.rs"]
mod tests;
