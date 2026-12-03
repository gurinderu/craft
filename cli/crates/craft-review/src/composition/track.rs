//! What the reviewer's profile makes of one track's plan: the allowed list's cut (realm @nick/craft,
//! node #844), then the `[lenses]` hold (node #644) over what the list kept.

use super::Composition;
use super::allow::Allowed;
use crate::profile::Profile;
use crate::prompts::PromptContext;
use crate::state::Track;

/// Composes `track`'s plan, the plan of `p`, as `ctx` says, `optional` the lenses the run bought,
/// `units` whether unit mode runs the contract lens on its units: the notes of what gave way, and
/// the coverage gaps of a part the list left with no lens — no lens round goes to it, nor the
/// contract lens the list names.
pub(crate) fn plan_of(
    track: &mut Track,
    p: &Profile,
    ctx: &PromptContext,
    (optional, units): (&[String], bool),
) -> (Vec<String>, Vec<String>) {
    let mut notes = Vec::new();
    let mut gap = Vec::new();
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
        // The contract lens runs beside the plan's first round, not in it, and the seam pass after
        // the rounds answers its questions: both cut with it, or would be, all the same.
        let contract = super::allow::CONTRACT;
        let named = allowed.names(&p.id, contract);
        if let Some(a) = plan.allowed.as_mut().filter(|_| units && !named) {
            a.cut
                .extend([contract, super::allow::SEAM].map(str::to_owned));
        }
        if emptied {
            track.dry = true;
            gap.push(crate::gaps::none_allowed(&p.id, &track.files));
            if units && named {
                gap.push(crate::gaps::contract_alone(&p.id));
            }
        }
    }
    let composition = listed_only(&ctx.composition, ctx.allowed.as_ref());
    notes.extend(super::hold(plan, &composition, &p.id, &asked));
    (notes, gap)
}

/// `c`'s lenses turned off or held, of those `allowed` names: a lens it does not name is cut, said
/// cut, and never turned off or held as well. (`--all-lenses` takes no composition, so it reads no
/// list here.)
pub(crate) fn listed_only(c: &Composition, allowed: Option<&Allowed>) -> Composition {
    let Some(a) = allowed else {
        return c.clone();
    };
    let listed = |n: &&String| super::split(n).is_some_and(|(p, l)| a.names(p, l));
    Composition {
        off: c.off.iter().filter(listed).cloned().collect(),
        first_round: c.first_round.iter().filter(listed).cloned().collect(),
    }
}
