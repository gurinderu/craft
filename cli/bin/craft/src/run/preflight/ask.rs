//! The probes of a round's models (realm @nick/craft, node #923): a one-line prompt each, all at
//! once, through the backend the tasks run through — `codex exec` and `pi -p` as a task runs,
//! opencode's `run` on craft's light `review-task` agent, a delegated run's through the delegating
//! OpenCode's own child session — with the model and the thinking level its tasks are sent with.
//! Each probe keeps its own bound, so a provider that hangs costs the round one bound, not one per
//! model.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use craft_agent::codex::Codex;
use craft_agent::opencode::stream::Marks;
use craft_agent::opencode::{OpenCode, Server};
use craft_agent::pi::Pi;
use craft_agent::{AgentBackend, AgentError, AgentReply, AgentRequest};
use tokio::task::JoinSet;

use super::super::HostKind;
use super::super::delegate::Delegate;
use super::super::opencode::TASK_AGENT;
use super::super::round::RoundCtx;

/// A model as a task is sent it, `None` the host's own, and the thinking level it is sent at.
pub(super) type Sent = (Option<String>, Option<String>);

/// What one probe came to, and what an opencode probe's error events marked apart from their words.
pub(super) type Outcome = (Result<AgentReply, AgentError>, Vec<Marks>);

/// How long one model's probe may take before it is said unchecked.
const DEADLINE: Duration = Duration::from_secs(120);

/// What the probe asks: a reply of one word, no tool and no file.
const PROMPT: &str = "craft checks that this model answers before its run starts. Reply with the single word OK and nothing else; use no tool and read no file.";

/// What a probe runs through, its own, so the probes of a round run as tasks of their own.
#[derive(Clone)]
struct Through {
    kind: HostKind,
    command: PathBuf,
    delegate: Option<Delegate>,
    opencode_server: Option<Arc<Server>>,
    root: PathBuf,
    timeout: Duration,
}

/// The probe's request for `sent`, named `name`, in the repository the tasks run in.
fn probe(ctx: &RoundCtx<'_>, (model, thinking): Sent, name: &str) -> AgentRequest {
    AgentRequest {
        label: format!("preflight {name}"),
        agent: (ctx.host.kind == HostKind::OpenCode).then(|| TASK_AGENT.to_owned()),
        prompt: PROMPT.to_owned(),
        model,
        thinking,
        schema: None,
        allowed_tools: Vec::new(),
        cwd: ctx.repo.to_path_buf(),
        needs_skills: true,
        extra_read_files: Vec::new(),
        extra_read_dirs: Vec::new(),
    }
}

/// Each probe's outcome, in the order `sent` names them, the probes run at once; `None` once a
/// stopping signal came first, the probes in flight stopped.
pub(super) async fn asked(
    ctx: &RoundCtx<'_>,
    sent: &[Sent],
    names: &[String],
) -> Option<Vec<Outcome>> {
    let through = Through {
        kind: ctx.host.kind,
        command: ctx.host.command.clone(),
        delegate: ctx.host.delegate.clone(),
        opencode_server: ctx.host.opencode_server.clone(),
        root: ctx.root.to_path_buf(),
        timeout: ctx.deadline.unwrap_or(DEADLINE),
    };
    let (mut probes, mut at) = (JoinSet::new(), HashMap::new());
    for (i, (s, name)) in sent.iter().zip(names).enumerate() {
        let (request, through) = (probe(ctx, s.clone(), name), through.clone());
        at.insert(
            probes
                .spawn(async move { ran(&through, &request).await })
                .id(),
            i,
        );
    }
    let mut stop = ctx.stop.clone();
    let stopped = async move {
        // A sender gone without a signal never stops the probes.
        if stop.wait_for(Option::is_some).await.is_err() {
            std::future::pending::<()>().await;
        }
    };
    let gathered = async {
        let mut got: Vec<Option<Outcome>> = sent.iter().map(|_| None).collect();
        while let Some(joined) = probes.join_next_with_id().await {
            // A probe whose task failed is said unchecked, with why.
            let (id, outcome) = match joined {
                Ok((id, outcome)) => (id, outcome),
                Err(e) => (
                    e.id(),
                    (
                        Err(AgentError::Failed {
                            subtype: format!("the probe's task failed: {e}"),
                        }),
                        Vec::new(),
                    ),
                ),
            };
            if let Some(slot) = at.get(&id).and_then(|&i| got.get_mut(i)) {
                *slot = Some(outcome);
            }
        }
        got.into_iter()
            .map(|o| {
                o.unwrap_or_else(|| {
                    (
                        Err(AgentError::Failed {
                            subtype: "the probe gave nothing back".into(),
                        }),
                        Vec::new(),
                    )
                })
            })
            .collect()
    };
    tokio::select! {
        outcomes = gathered => Some(outcomes),
        () = stopped => None,
    }
}

/// `request` through the host's backend, as the round's tasks run, within its bound — [`DEADLINE`],
/// or the deadline the round gives every task, where it gives one (tests).
async fn ran(through: &Through, request: &AgentRequest) -> Outcome {
    let env = vec![(
        "CLAUDE_PLUGIN_ROOT".to_owned(),
        through.root.display().to_string(),
    )];
    let (command, timeout) = (through.command.clone(), through.timeout);
    let ran = async {
        match through.kind {
            HostKind::Agy => (
                super::super::host::agy(command, &through.root)
                    .run(request)
                    .await,
                Vec::new(),
            ),
            HostKind::Codex => {
                let codex = Codex {
                    command,
                    timeout,
                    env,
                };
                (codex.run(request).await, Vec::new())
            }
            HostKind::Pi => {
                let pi = Pi {
                    command,
                    timeout,
                    env,
                };
                (pi.run(request).await, Vec::new())
            }
            HostKind::OpenCode if let Some(delegate) = &through.delegate => {
                (delegate.run(request).await, Vec::new())
            }
            HostKind::OpenCode => {
                let mut env = env;
                let server = through.opencode_server.as_ref().map(|s| {
                    env.extend(s.client_env());
                    s.url().to_owned()
                });
                let opencode = OpenCode {
                    command,
                    timeout,
                    env,
                    server,
                    ..OpenCode::default()
                };
                opencode.run_read(request).await
            }
        }
    };
    tokio::time::timeout(timeout, ran)
        .await
        .unwrap_or_else(|_elapsed| (Err(AgentError::TimedOut(timeout)), Vec::new()))
}
