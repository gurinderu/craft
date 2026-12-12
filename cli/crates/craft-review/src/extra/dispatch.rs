//! Each extra lens's task, handed out beside the first lens round or alone.

use super::How;
use crate::agent::Model;
use crate::content::{self, ContentError};
use crate::prompts;
use crate::state::{RunState, Task, TaskKind};

/// Each extra lens's task beside the first round, told what the pool holds and the rule files of
/// the first profile's plan; marks the lenses reached.
///
/// # Errors
/// When a prompt cannot be rendered or the findings schema read.
pub(crate) fn tasks(run: &mut RunState) -> Result<Vec<Task>, ContentError> {
    if run.extra.reached || run.extra.how == How::Off {
        return Ok(Vec::new());
    }
    run.extra.reached = true;
    let prior = prompts::prior_found_summary(&run.rounds.pool);
    let rules = run
        .tracks
        .first()
        .and_then(|t| t.plan.as_ref())
        .map(|p| p.repo_rules.clone())
        .unwrap_or_default();
    let mut out = Vec::new();
    for (i, agent) in run.extra.agents.iter().enumerate() {
        let safe: String = agent
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let mut task = Task::new(
            format!("extra-{i}-{safe}"),
            format!("extra-lens:{}", crate::plain::visible(agent)),
            prompts::extra_lens_prompt(&run.context, agent, &prior, &rules)?,
            Model::Opus,
            content::schema("findings")?,
            TaskKind::Extra {
                agent: agent.clone(),
            },
        );
        task.consumer_agent = Some(agent.clone());
        out.push(task);
    }
    Ok(out)
}
