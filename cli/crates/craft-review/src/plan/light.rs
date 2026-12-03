//! The light pass: the diff-scoped lenses and those the diff calls for, one round; and, once the plan
//! has had its last say, the scoped roster for a light plan left with nothing chosen for the change.

use serde_json::Value;

use super::{Plan, PlanInput, blanket, chose, production, push_missing, scout_strings, unindexed};
use crate::profile::Profile;

/// What a light pass reads: the lenses not of the whole diff, and those of it the diff calls for
/// (`forced`).
pub(super) struct Scope {
    whole: Vec<String>,
    forced: Vec<String>,
}

impl Scope {
    /// The scope of `p`'s light pass over its files `own`: `tests` and `intent` on production code,
    /// `reconciler` and `failure-windows` on controller code (or `failure-windows` alone where the
    /// scout chose it), `compat` on a contract path.
    pub(super) fn of(
        p: &Profile,
        (scout, controllers): (Option<&Value>, bool),
        (contract, own): (bool, &[String]),
    ) -> Self {
        let in_roster = |ls: &[&str]| -> Vec<String> {
            ls.iter()
                .filter(|l| p.offers(l))
                .map(|l| (*l).to_owned())
                .collect()
        };
        let mut forced = Vec::new();
        if production(p, own) {
            forced.extend(in_roster(&["tests", "intent"]));
        }
        if controllers {
            forced.extend(in_roster(&["reconciler", "failure-windows"]));
        } else if chose(scout, "failure-windows") {
            // A failure window the scout saw outside a controller: a write pair, a retry, a resume.
            forced.extend(in_roster(&["failure-windows"]));
        }
        if contract {
            forced.extend(in_roster(&["compat"]));
        }
        Self {
            whole: p.flagged(|l| l.whole_diff),
            forced,
        }
    }

    fn holds(&self, l: &String) -> bool {
        !self.whole.contains(l) || self.forced.contains(l)
    }
}

/// The plan cut to `scope`, the lenses it calls for added, one round.
pub(super) fn trim(scope: &Scope, plan: &mut Plan) {
    let mut out = Vec::new();
    for l in plan
        .lenses
        .iter()
        .filter(|l| scope.holds(l))
        .chain(&scope.forced)
    {
        push_missing(&mut out, l);
    }
    plan.light_skipped = plan
        .lenses
        .iter()
        .filter(|l| !scope.holds(l))
        .cloned()
        .collect();
    plan.lenses = out;
    plan.max_rounds = 1;
}

/// The scoped roster joined to a light plan, signals and data judged, that holds nothing chosen for
/// the change: every lens of it an always one the scout did not pick, or strict mode's own
/// `maintainability`, none of them bought. The roster is filtered as the plan was: no metrics lens
/// without a code-metrics index, none that reads nothing of the part. It takes no conditional lens,
/// so no signal-gated one: a gated lens is conditional, or its profile is refused at load.
pub(super) fn fallback(input: PlanInput<'_>, scope: &Scope, plan: &mut Plan) {
    let p = input.profile;
    let mut chosen = scout_strings(input.scout, "lenses");
    chosen.extend(crate::optional::bought(p, input.optional));
    let automatic = |l: &String| {
        !chosen.contains(l)
            && (p.always_lenses.contains(l) || (input.strict && l == "maintainability"))
    };
    if !plan.lenses.iter().all(automatic) {
        return;
    }
    let unindexed = unindexed(p, input.metrics);
    for l in blanket(p, input.optional).iter().filter(|l| {
        scope.holds(l) && !unindexed.contains(l) && !p.reads_nothing(l, input.read_paths)
    }) {
        push_missing(&mut plan.lenses, l);
    }
}
