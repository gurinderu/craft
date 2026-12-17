//! The run moved on: derived again from its answers and the scopes git observed, its next phase's
//! tasks handed out, or its end.

use crate::TriageError;
use crate::run::Phase;
use crate::run::{Ask, Finished, Progress, run};
use crate::state::{Task, TriageState};
use craft_step::TaskState;

use super::answers::TaskAnswers;

/// Hands out each of `asks` not handed out yet. A memory judge asked another prompt than the one
/// its task holds ([`crate::kind::TriageKind::read_by_prompt`]) is asked anew under an id of its
/// own, so no answer file of the old one is read for it; the old one, pending, is failed rather
/// than run for nothing.
pub(super) fn hand_out(tasks: &mut Vec<Task>, asks: Vec<Ask>) {
    for a in asks {
        let by_prompt = a.kind.read_by_prompt();
        let asked = |t: &Task| t.kind == a.kind && (!by_prompt || t.prompt == a.prompt);
        if tasks.iter().any(asked) {
            continue;
        }
        let mut id = a.id.clone();
        let mut n = 2;
        while tasks.iter().any(|t| t.id == id) {
            id = format!("{}-again{n}", a.id);
            n += 1;
        }
        for t in tasks.iter_mut().filter(|t| t.kind == a.kind && t.pending()) {
            t.state = TaskState::Failed;
            t.error = Some(format!(
                "asked over another record list than this run builds; asked again as {id}"
            ));
        }
        tasks.push(Task::new(id, a.label, a.prompt, a.model, a.schema, a.kind));
    }
}

/// The run derived from its answers and the scopes git observed, what git observed kept.
fn derive(s: &mut TriageState) -> Result<Progress, TriageError> {
    let answers = TaskAnswers(&s.tasks);
    let seen = std::cell::RefCell::new(s.seen.clone());
    let repo = s.cwd.clone();
    let p = run(&s.args, &answers, &|ds| seen.borrow_mut().scope(&repo, ds))?;
    s.seen = seen.into_inner();
    Ok(p)
}

/// When a memory judge is pending, the run is derived again and each judge the phase asks now
/// whose pending task holds a prompt this binary does not build — handed out by another release
/// before a stop — is failed, not run again, and asked anew ([`hand_out`]); one it builds stays as
/// it is. Only the judges of the phase asked now are compared: a pending judge of another phase
/// is left as it is.
///
/// # Errors
/// When a prompt or schema cannot be rendered.
pub(super) fn refresh(s: &mut TriageState) -> Result<(), TriageError> {
    if !s
        .tasks
        .iter()
        .any(|t| t.pending() && t.kind.read_by_prompt())
    {
        return Ok(());
    }
    let Progress::Asks(_, asks) = derive(s)? else {
        return Ok(());
    };
    let stale = |a: &Ask| {
        let other = |t: &Task| t.pending() && t.kind == a.kind && t.prompt != a.prompt;
        a.kind.read_by_prompt() && s.tasks.iter().any(other)
    };
    let asks: Vec<Ask> = asks.into_iter().filter(stale).collect();
    hand_out(&mut s.tasks, asks);
    Ok(())
}

/// The run derived from its answers: the next phase's tasks handed out, or the finished run.
pub(super) fn advance(s: &mut TriageState) -> Result<Option<Finished>, TriageError> {
    match derive(s)? {
        Progress::Asks(phase, asks) => {
            s.phase = phase;
            let before = s.tasks.len();
            hand_out(&mut s.tasks, asks);
            if s.tasks.len() == before {
                return Err(TriageError::Stuck(phase));
            }
            Ok(None)
        }
        Progress::Done(done) => {
            s.phase = Phase::Done;
            Ok(Some(*done))
        }
    }
}
