//! The probe of one model (realm @nick/craft, node #923): a one-line prompt through the backend the
//! tasks run through — `codex exec` and `pi -p` as a task runs, opencode's `run` on craft's light
//! `review-task` agent, a delegated run's through the delegating OpenCode's own child session —
//! with the model and the thinking level its tasks are sent with.

use std::time::Duration;

use craft_agent::codex::Codex;
use craft_agent::opencode::OpenCode;
use craft_agent::pi::Pi;
use craft_agent::{AgentBackend, AgentError, AgentReply, AgentRequest};

use super::super::HostKind;
use super::super::opencode::TASK_AGENT;
use super::super::round::RoundCtx;

/// A model as a task is sent it, `None` the host's own, and the thinking level it is sent at.
pub(super) type Sent = (Option<String>, Option<String>);

/// How long one model's probe may take before it is said unchecked.
const DEADLINE: Duration = Duration::from_secs(120);

/// What the probe asks: a reply of one word, no tool and no file.
const PROMPT: &str = "craft checks that this model answers before its run starts. Reply with the single word OK and nothing else; use no tool and read no file.";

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
    }
}

/// The probe's outcome; `None` once a stopping signal came first.
pub(super) async fn asked(
    ctx: &RoundCtx<'_>,
    sent: Sent,
    name: &str,
) -> Option<Result<AgentReply, AgentError>> {
    let request = probe(ctx, sent, name);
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
