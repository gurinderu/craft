//! A resume whose memory recall is still to run, on a host that cannot reach the MCP store the
//! repository pins (realm @nick/craft, node #923): a resume takes no memory flags, so it is refused
//! and told the host to resume on. What is still to run, and whether the launcher gave records, is
//! read from each kind's own saved state: the review asks its recall beside its scouts and drops it
//! once answered; the triage asks it after gathering and keeps every task it handed out; the audit
//! marks its memory recalled once it took the answer.

use std::path::Path;

use craft_step::TaskState;

use super::super::host::Host;
use super::{ENV, blocked, top};

/// What a saved run says of its memory: whether its recall is still to run, and whether its
/// launcher gave records of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Saved {
    pub(crate) to_run: bool,
    pub(crate) gave: bool,
}

/// A review's: its recall a task still pending; the launcher's records in its memory.
pub(crate) fn review(dir: &Path) -> Saved {
    let Ok(s) = craft_review::state::load(dir) else {
        return Saved::default();
    };
    let recall = |t: &craft_review::state::Task| {
        matches!(t.kind, craft_review::state::TaskKind::Recall { .. })
            && t.state == TaskState::Pending
    };
    Saved {
        to_run: s.tasks.iter().any(recall),
        gave: s.memory.passed.is_some(),
    }
}

/// A triage's: asked a recall and no recall task of it settled yet, handed out or not.
pub(crate) fn triage(s: &craft_triage::state::TriageState) -> Saved {
    let settled = |t: &craft_triage::state::Task| {
        matches!(t.kind, craft_triage::kind::TriageKind::Recall { .. })
            && t.state != TaskState::Pending
    };
    Saved {
        to_run: !s.args.no_recall && !s.tasks.iter().any(settled),
        gave: s.args.prior_decisions.is_some(),
    }
}

/// An audit's: asked a recall and its memory not yet recalled; a run saved before memory adds none.
pub(crate) fn audit(s: &craft_audit::state::AuditState) -> Saved {
    let memory = s.memory.as_ref();
    Saved {
        to_run: !s.args.no_recall && memory.is_some_and(|m| !m.recalled),
        gave: s.args.prior_decisions.is_some() || memory.is_some_and(|m| m.inner.passed.is_some()),
    }
}

/// The refusal of a resume over `root` whose recall is still to run on a host that cannot reach
/// the MCP store `root` pins (`env` first), its launcher having given no records.
pub(crate) fn resume_refusal(
    host: &Host,
    root: &Path,
    env: Option<&str>,
    saved: Saved,
) -> Option<String> {
    let (pin, why) = blocked(host, root, env, saved.gave || !saved.to_run)?;
    Some(format!(
        "the project's memory is pinned to `{}` ({}), and this run's recall has not run yet but cannot reach it here: {why}. Resume it on a host whose recall reaches the store — an OpenCode listing craft's `memory-recall` agent, or Claude Code",
        pin.value, pin.from
    ))
}

/// [`resume_refusal`] for a run over `repo`.
pub(crate) fn resume_refusal_in(host: &Host, repo: &Path, saved: Saved) -> Option<String> {
    resume_refusal(host, &top(repo), std::env::var(ENV).ok().as_deref(), saved)
}
