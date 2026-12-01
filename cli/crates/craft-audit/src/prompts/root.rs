//! The craft installation every task's rubrics are read from (realm @nick/craft, #714): unknown,
//! no task is handed out, since each would be INCOMPLETE before its agent ran; moved, a resume
//! binds what it hands out from then on against the root its invocation names.

use std::path::Path;

use craft_review::prompts::holds_skills;

use crate::state::AuditState;

/// What a run whose installation is unknown says, in its step and its report.
pub const UNROOTED: &str = "INCOMPLETE: no agent was handed out — the craft installation root is \
     unknown (none was named, or the one named holds no `skills/`), and every task must read its \
     rubrics from the installation. Resume naming it: \
     `--craft-root <the craft plugin directory>` (or `CRAFT_ROOT`) on `craft audit submit --resume` \
     or `craft audit run --run`.";

/// Whether the run knows where its installation is: a root it names that holds the skills, as
/// [`rehome`] and the prompts' skill files take one.
#[must_use]
pub fn known(s: &AuditState) -> bool {
    s.args
        .craft_root
        .as_deref()
        .is_some_and(|r| !r.is_empty() && holds_skills(Path::new(r)))
}

/// Whether nothing may be handed out, as the installation is unknown; says so in the run's notes.
pub(crate) fn unrooted(s: &mut AuditState) -> bool {
    if known(s) {
        return false;
    }
    craft_step::take::note(&mut s.notes, &[UNROOTED.to_owned()]);
    true
}

/// Takes `given`, the root the invocation names, in place of the saved one when it holds the
/// installation's skills and differs from it; says whether it did. A root holding no skills is
/// no installation, and the saved one is kept.
pub(crate) fn rehome(s: &mut AuditState, given: Option<&str>) -> bool {
    let Some(root) = given.filter(|r| !r.is_empty()) else {
        return false;
    };
    if s.args.craft_root.as_deref() == Some(root) || !holds_skills(Path::new(root)) {
        return false;
    }
    s.args.craft_root = Some(root.to_owned());
    s.notes.retain(|n| n != UNROOTED);
    true
}

/// Binds `tasks` still pending against the run's current installation, as they are handed out
/// again under it.
pub(crate) fn rebind(s: &mut AuditState) {
    let ctx = super::context(s);
    for task in s.tasks.iter_mut().filter(|t| t.pending()) {
        super::rubric::rebind(&ctx, task);
    }
}
