//! A round's tasks as requests to the host, before any runs (realm @nick/craft, nodes #453, #496):
//! each task's request, a stale answer removed first; a task whose request cannot be made left
//! unanswered; and what the round ran weaker than asked — an agent's body not found, or an opencode
//! agent missing whose task ran on `review-task`.

use std::collections::BTreeMap;

use craft_agent::AgentRequest;

use super::HostKind;
use super::attempt::Placed;
use super::identity::Via;
use super::opencode::{RECALL_AGENT, TASK_AGENT, mcp_recall, placement};
use super::outcome::Outcome;
use super::round::RoundCtx;
use super::task::{Rubric, Task, rubric_of};

/// The requests a round runs, and what was settled before any ran.
#[derive(Default)]
pub(crate) struct Prepared {
    pub(crate) requests: Vec<AgentRequest>,
    /// The task each request is, by index.
    pub(crate) ran: Vec<usize>,
    pub(crate) outcomes: BTreeMap<usize, Outcome>,
    /// How each request was placed, by index as `requests`.
    pub(crate) placed: Vec<Placed>,
    /// The agents whose body was not found, and how many tasks named each.
    missing: BTreeMap<String, u64>,
    /// The agents the host lacks whose tasks ran on another, and how many.
    moved: BTreeMap<String, u64>,
    /// Distinct host-specific degraded notes observed while preparing this round's requests.
    host_notes: Vec<String>,
}

/// Each task as its request, a stale answer removed first. One fresh wave nonce is shared across
/// all parallel tasks prepared in this call so OpenCode tasks keep a byte-identical prefix through
/// Tiers 0–2 while every later wave gets a new nonce (realm @nick/craft, node #1046).
pub(crate) fn prepare(tasks: &[Task], ctx: &RoundCtx<'_>) -> Prepared {
    let mut p = Prepared::default();
    let wave_nonce = super::host::nonce();
    for (i, task) in tasks.iter().enumerate() {
        // A stale answer from an earlier attempt is never read as this one's.
        let _gone = std::fs::remove_file(&task.answer_file);
        let rubric = rubric_of(task, ctx.root, ctx.repo);
        if !rubric.missing().is_empty() {
            *p.missing.entry(rubric.missing().to_owned()).or_default() += 1;
        }
        let place = (ctx.host.kind == HostKind::OpenCode)
            .then(|| placement(task, ctx.host.agents.as_deref(), mcp_recall(task, ctx.repo)));
        if let Some(agent) = place.as_ref().and_then(|pl| pl.degraded.clone()) {
            *p.moved.entry(agent).or_default() += 1;
        }
        let own = place.is_some_and(|pl| pl.own);
        match ctx
            .host
            .request_with_nonce(task, &rubric.body, (ctx.root, ctx.repo), &wave_nonce)
        {
            Ok((r, note)) => {
                if let Some(note) = note
                    && !p.host_notes.contains(&note)
                {
                    p.host_notes.push(note);
                }
                let craft_run = ctx.host.kind == HostKind::OpenCode && ctx.host.delegate.is_none();
                p.placed.push(Placed {
                    model: r.model.clone(),
                    agent: r.agent.clone(),
                    body: body_source(own, &rubric),
                    via: craft_run.then(|| Via::tasks(ctx.host, ctx.root, &r.cwd)),
                });
                p.requests.push(r);
                p.ran.push(i);
            }
            Err(why) => {
                p.outcomes.insert(
                    i,
                    Outcome::Unanswered {
                        why,
                        said: None,
                        wrote: None,
                    },
                );
            }
        }
    }
    p
}

/// Where a task's prompt body comes from: craft's own agent on the host (`own`), else the Claude
/// Code agent's body the message carries, or none (`bare`), as [`super::host::Host::request_with_nonce`]
/// writes it.
fn body_source(own: bool, rubric: &Rubric) -> String {
    if own {
        "own".to_owned()
    } else if rubric.body.is_empty() {
        "bare".to_owned()
    } else {
        format!("claude-code:{}", rubric.agent)
    }
}

impl Prepared {
    /// The degraded notes of round `round`.
    pub(crate) fn notes(&self, round: usize, host: &str) -> Vec<String> {
        let missing = self.missing.iter().map(|(agent, n)| format!("round {round}: {n} task(s) named `{agent}`, whose prompt body the {host} driver did not find, and ran on the bare task prompt — this run is weaker than a normal one, not broken."));
        let moved = self.moved.iter().map(|(agent, n)| {
            if agent == RECALL_AGENT {
                format!("round {round}: the memory recall ran on `{TASK_AGENT}`, which has none of the memory store's tools: this {host} does not list craft's `{RECALL_AGENT}` agent (add the craft package of this release, or rerun integrations/opencode/install.sh), so it cannot read an MCP memory store.")
            } else {
                format!("round {round}: {n} task(s) named `{agent}`, an agent this {host} does not have or that may not read craft's skills under this run's plugin root, and ran on `{TASK_AGENT}` with its prompt body.")
            }
        });
        let host_notes = self
            .host_notes
            .iter()
            .map(|note| format!("round {round}: {note}"));
        missing.chain(moved).chain(host_notes).collect()
    }
}

#[cfg(test)]
#[path = "prepare_tests.rs"]
mod tests;
