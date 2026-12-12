//! The one recall, beside the first pass's lenses. Its failure is kept as degraded memory;
//! neither a later pass nor a stopped run loses the source or launches another recall.

use craft_review::memory::{Ask, Memory, RecallCut};
use craft_step::{Model, TaskState};

use crate::AuditError;
use crate::kind::AuditKind;
use crate::state::{AuditState, Task};

use super::{AuditMemory, paths};

pub(super) fn task(s: &AuditState, ask: Ask, kind: AuditKind) -> Task {
    Task::new(
        format!("memory-{}-{}", s.pass, ask.id),
        ask.label,
        format!(
            "{}{}",
            craft_review::prompts::work_directive(&s.cwd.display().to_string(), "audit"),
            ask.prompt
        ),
        Model::Sonnet,
        ask.schema,
        kind,
    )
}

pub(crate) fn open(s: &mut AuditState) -> Result<(), AuditError> {
    let inner = Memory::open(s.args.prior_decisions.take())
        .recalling(!s.args.no_recall, s.args.recall_degraded.as_deref());
    s.memory = Some(AuditMemory {
        inner,
        ..AuditMemory::default()
    });
    if !s.args.no_recall && s.gate.exit().is_none() {
        let pin = craft_review::memory::pin::pinned_in(&s.cwd);
        let (mut ask, RecallCut { cut, grouped }) =
            Memory::recall_ask(&paths(s), "HEAD", pin.as_ref())?;
        ask.prompt = format!(
            "This is a whole-project audit: the paths below are audited files, not a diff. Recall for all listed paths, including unchanged files.\n\n{}",
            ask.prompt
        );
        s.tasks
            .push(task(s, ask, AuditKind::Recall { cut, grouped }));
    }
    Ok(())
}

pub(crate) fn take(s: &mut AuditState) {
    let paths = paths(s);
    let Some(memory) = s.memory.as_mut().filter(|m| !m.recalled) else {
        return;
    };
    if let Some((task, cut, grouped)) = s.tasks.iter().find_map(|t| match t.kind {
        AuditKind::Recall { cut, grouped } => Some((t, cut, grouped)),
        AuditKind::Match
        | AuditKind::Rule
        | AuditKind::Lens { .. }
        | AuditKind::Verify { .. }
        | AuditKind::Dimension { .. } => None,
    }) {
        let answer = task
            .answer
            .as_ref()
            .filter(|_| task.state == TaskState::Answered);
        memory
            .inner
            .take_recalled(answer, RecallCut { cut, grouped }, &paths);
    }
    memory.recalled = true;
    craft_step::take::note(&mut s.degraded, &memory.inner.source.degraded_notes());
}
