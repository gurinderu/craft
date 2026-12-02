//! What the reviewer's profile makes of one track's plan: the allowed list's cut (realm @nick/craft,
//! node #844), then the `[lenses]` hold (node #644) over what the list kept.

use crate::profile::Profile;
use crate::prompts::PromptContext;
use crate::state::Track;

/// Composes `track`'s plan, the plan of `p`, as `ctx` says, `optional` the lenses the run bought,
/// `units` whether unit mode runs the contract lens on its units: the notes of what gave way, and
/// the coverage gap of a part the list left with no lens — no lens round goes to it.
pub(crate) fn plan_of(
    track: &mut Track,
    p: &Profile,
    ctx: &PromptContext,
    (optional, units): (&[String], bool),
) -> (Vec<String>, Option<String>) {
    let mut notes = Vec::new();
    let mut gap = None;
    let Some(plan) = track.plan.as_mut() else {
        return (notes, gap);
    };
    let mut asked = crate::optional::bought(p, optional);
    if ctx.strict {
        asked.push("maintainability".into());
    }
    if let Some(allowed) = &ctx.allowed {
        let (said, emptied) = super::allow::cut(plan, allowed, &p.id, &mut asked);
        notes.extend(said);
        // The contract lens runs beside the plan's first round, not in it: cut, or would be, all
        // the same.
        let contract = super::allow::CONTRACT;
        let cut = units && !allowed.names(&p.id, contract);
        if let Some(a) = plan.allowed.as_mut().filter(|_| cut) {
            a.cut.push(contract.to_owned());
        }
        if emptied {
            track.dry = true;
            gap = Some(crate::gaps::none_allowed(&p.id, &track.files));
        }
    }
    notes.extend(super::hold(plan, &ctx.composition, &p.id, &asked));
    (notes, gap)
}
