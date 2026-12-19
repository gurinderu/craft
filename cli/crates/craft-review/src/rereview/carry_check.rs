//! The carry-check of a prior finding its author set aside (`rejected`, `justified`), as the
//! engine's adjudicate track runs it (`applyCarry` in `integrations/shared/review-adjudicate-priors.mjs`): one
//! agent decides only whether the code around it changed since the prior round's head. Changed, the
//! author's word no longer covers it and it is reopened — still open, counted by its severity, and
//! adjudicated by the next round. Unchanged, it has had its one confirmation and retires, leaving a
//! `dismissed` tombstone. No answer, it stays carried and is asked again next round.

use serde_json::Value;

use super::{Chain, Fate};
use crate::absorbed::{REOPENED, base_why};
use crate::agent::Model;
use crate::content::{self, ContentError};
use crate::memory::SKIPPED;
use crate::prompts::{self, PromptContext};
use crate::state::{Task, TaskKind, TaskState};

/// One carry-check per prior its author set aside, on the engine's cull model.
///
/// # Errors
/// When a prompt cannot be rendered or the schema read.
pub(super) fn tasks(ctx: &PromptContext, chain: &Chain) -> Result<Vec<Task>, ContentError> {
    let Some(from) = chain.prior.as_ref().and_then(super::PriorRun::carry_from) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for (i, p) in chain.priors.iter().enumerate() {
        if p.fate != Fate::Carried {
            continue;
        }
        out.push(Task::new(
            format!("carry-{i}"),
            format!(
                "carry:{}:{}",
                crate::plain::visible(&p.row.file),
                p.row.line
            ),
            prompts::carry_prompt(ctx, &p.row, from)?,
            Model::Sonnet,
            content::schema("changed")?,
            TaskKind::CarryCheck { prior: i },
        ));
    }
    Ok(out)
}

/// Takes the carry-checks' answers among `tasks` into the chain's priors. Returns the notes of the
/// checks that gave no answer.
pub(super) fn judge(chain: &mut Chain, tasks: &[Task]) -> Vec<String> {
    let mut notes = Vec::new();
    let mut reopened = Vec::new();
    for t in tasks {
        let TaskKind::CarryCheck { prior } = t.kind else {
            continue;
        };
        let Some(p) = chain.priors.get_mut(prior) else {
            continue;
        };
        let answer = t.answer.as_ref().filter(|_| t.state == TaskState::Answered);
        match answer.and_then(|a| a.get("changed")).and_then(Value::as_bool) {
            None => notes.push(format!(
                "the carry-check of {}:{} gave no valid answer ({}): the finding its author set aside stays carried and is checked again next round",
                p.row.file,
                p.row.line,
                t.error.as_deref().unwrap_or("no answer")
            )),
            Some(true) => {
                // A record set it aside before any verifier judged it: its verifier is shown no
                // record's text, so it is told to judge the finding, not a justification.
                let why = if p.row.tier == SKIPPED {
                    "set aside by the project memory before any verifier judged it, but the code around it changed — verify the finding afresh".to_owned()
                } else {
                    format!(
                        "dismissed as {}, but the code around it changed — re-verify the justification",
                        p.row.disposition
                    )
                };
                p.row.why = format!("{}{REOPENED}{why})", base_why(&p.row.why));
                p.row.disposition = "open".into();
                p.fate = Fate::StillOpen;
                reopened.push(prior);
            }
            Some(false) => p.fate = Fate::Retired,
        }
    }
    chain.reopened.extend(reopened);
    notes
}
