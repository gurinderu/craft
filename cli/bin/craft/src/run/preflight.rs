//! Each model a run's tasks name, tried once with the cheapest request its host allows before the
//! first task that names it is dispatched (realm @nick/craft, node #923): a model its provider
//! refuses — a price cap, an unknown model, the account's balance or quota, a missing login —
//! stops the run there, none of its tasks dispatched, rather than after every agent of a round
//! died on it. The request is a one-line prompt through the backend the tasks run through —
//! opencode's on craft's light `review-task` agent, a delegated run's through the delegating
//! OpenCode's own child session — and its failure is read by the readers a task's is
//! ([`judge`]). `--no-preflight` turns it off.

mod judge;

use std::time::Duration;

use craft_agent::codex::Codex;
use craft_agent::opencode::OpenCode;
use craft_agent::pi::Pi;
use craft_agent::{AgentBackend, AgentError, AgentReply, AgentRequest};

use super::HostKind;
use super::events::Event;
use super::host::Host;
use super::opencode::TASK_AGENT;
use super::round::{RoundCtx, RoundResult};
use super::task::Task;
use judge::{Judged, judged};

/// How long one model's probe may take before it is said unchecked.
const DEADLINE: Duration = Duration::from_secs(120);

/// What the probe asks: a reply of one word, no tool and no file.
const PROMPT: &str = "craft checks that this model answers before its run starts. Reply with the single word OK and nothing else; use no tool and read no file.";

/// What the loop does with a round after its models were checked.
#[derive(Debug)]
pub(crate) enum Checked {
    /// Dispatch it, with the degraded notes of each model that could not be checked.
    Go(Vec<String>),
    /// Dispatch nothing: the round's result as the loop reads a round's — the limit it met, or
    /// the stop (`login`) — and the line the run's record carries beside the stop's cause.
    Stop(Box<RoundResult>, Option<String>),
}

/// The models a run checked, each once in the process.
#[derive(Debug, Default)]
pub(crate) struct Preflight {
    on: bool,
    checked: Vec<Option<String>>,
}

impl Preflight {
    pub(crate) fn new(on: bool) -> Self {
        Self {
            on,
            checked: Vec::new(),
        }
    }

    /// Checks each model of `tasks` not checked yet, in the order the tasks name them; a stopping
    /// signal ends the check, the round left to see it.
    pub(crate) async fn check(&mut self, ctx: &RoundCtx<'_>, tasks: &[Task]) -> Checked {
        let mut notes = Vec::new();
        if !self.on {
            return Checked::Go(notes);
        }
        for model in models_of(ctx.host, tasks) {
            if self.checked.contains(&model) {
                continue;
            }
            self.checked.push(model.clone());
            let name = shown(ctx.host, model.as_deref());
            let Some(outcome) = asked(ctx, model).await else {
                return Checked::Go(notes);
            };
            match judged(ctx.host, &outcome) {
                Judged::Fine => (ctx.log)(&format!("preflight: {name} answers")),
                Judged::Said(why) => (ctx.log)(&format!("preflight: {name} — {why}")),
                Judged::Noted(why) => {
                    let note = format!(
                        "preflight: {name} could not be checked before its first task ({why}); a refusal of it shows only when its tasks fail"
                    );
                    (ctx.log)(&format!("⚠️ {note}"));
                    (ctx.emit)(Event::Degraded { note: note.clone() });
                    notes.push(note);
                }
                Judged::Limit(text) => {
                    (ctx.log)(&format!(
                        "⛔ preflight: {name} — {}; no task is dispatched",
                        super::provider::stop_cause(&text)
                    ));
                    (ctx.emit)(Event::UsageLimit { text: text.clone() });
                    return Checked::Stop(stopped(notes, Some(text), None), None);
                }
                Judged::Refused(why) => {
                    let line = format!("preflight: {name} was refused before any task ran: {why}");
                    (ctx.log)(&format!("⛔ {line}"));
                    let stop = format!(
                        "{line}; nothing was dispatched — choose another model with --models, or fix the provider's account"
                    );
                    return Checked::Stop(stopped(notes, None, Some(stop)), Some(line));
                }
            }
        }
        Checked::Go(notes)
    }
}

/// A round that dispatched nothing: its notes, and the limit or the stop it ended on.
fn stopped(
    degraded: Vec<String>,
    limit: Option<String>,
    login: Option<String>,
) -> Box<RoundResult> {
    Box::new(RoundResult {
        degraded,
        limit,
        login,
        ..RoundResult::default()
    })
}

/// The host's model for each task, as its request names it (`None`: the host's own), each once.
fn models_of(host: &Host, tasks: &[Task]) -> Vec<Option<String>> {
    let mut models = Vec::new();
    for t in tasks {
        let model = host.models.get(&t.model).cloned();
        if !models.contains(&model) {
            models.push(model);
        }
    }
    models
}

/// A model as the log names it.
fn shown(host: &Host, model: Option<&str>) -> String {
    model.map_or_else(|| format!("{}'s own model", host.name()), str::to_owned)
}

/// The probe's request for `model`, in the repository the tasks run in.
fn probe(ctx: &RoundCtx<'_>, model: Option<String>) -> AgentRequest {
    AgentRequest {
        label: format!("preflight {}", shown(ctx.host, model.as_deref())),
        agent: (ctx.host.kind == HostKind::OpenCode).then(|| TASK_AGENT.to_owned()),
        prompt: PROMPT.to_owned(),
        model,
        thinking: None,
        schema: None,
        allowed_tools: Vec::new(),
        cwd: ctx.repo.to_path_buf(),
    }
}

/// The probe's outcome; `None` once a stopping signal came first.
async fn asked(
    ctx: &RoundCtx<'_>,
    model: Option<String>,
) -> Option<Result<AgentReply, AgentError>> {
    let request = probe(ctx, model);
    let mut stop = ctx.stop.clone();
    let stopped = async move {
        // A sender gone without a signal never stops the probe.
        if stop.wait_for(Option::is_some).await.is_err() {
            std::future::pending::<()>().await;
        }
    };
    tokio::select! {
        outcome = ran(ctx, &request) => Some(outcome),
        () = stopped => None,
    }
}

/// `request` through the host's backend, as the round's tasks run, within [`DEADLINE`] — or the
/// deadline the round gives every task, where it gives one (tests).
async fn ran(ctx: &RoundCtx<'_>, request: &AgentRequest) -> Result<AgentReply, AgentError> {
    let env = vec![(
        "CLAUDE_PLUGIN_ROOT".to_owned(),
        ctx.root.display().to_string(),
    )];
    let command = ctx.host.command.clone();
    let timeout = ctx.deadline.unwrap_or(DEADLINE);
    let ran = async {
        match ctx.host.kind {
            HostKind::Codex => {
                let codex = Codex {
                    command,
                    timeout,
                    env,
                };
                codex.run(request).await
            }
            HostKind::Pi => {
                let pi = Pi {
                    command,
                    timeout,
                    env,
                };
                pi.run(request).await
            }
            HostKind::OpenCode if let Some(delegate) = &ctx.host.delegate => {
                delegate.run(request).await
            }
            HostKind::OpenCode => {
                let opencode = OpenCode {
                    command,
                    timeout,
                    env,
                    ..OpenCode::default()
                };
                opencode.run(request).await
            }
        }
    };
    tokio::time::timeout(timeout, ran)
        .await
        .unwrap_or(Err(AgentError::TimedOut(timeout)))
}
