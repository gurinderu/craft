//! The light pass: the plan cut to the lenses not of the whole diff and those of it the change calls
//! for, one round. It only cuts: a light plan is never more than the full plan of the same change,
//! and takes nothing in place of what it cut (realm @nick/craft, node #880).

use serde_json::Value;

use super::{Plan, calls_for_tests, chose, production};
use crate::profile::Profile;

/// What a light pass reads: the lenses not of the whole diff, and those of it the diff calls for
/// (`called`).
pub(super) struct Scope {
    whole: Vec<String>,
    called: Vec<String>,
}

impl Scope {
    /// The scope of `p`'s light pass over its files `own`: `tests` where they call for it, `intent`
    /// on production code or prose, which no per-file lens reads (realm @nick/craft, node #934),
    /// `reconciler` and `failure-windows` on controller code (or
    /// `failure-windows` alone where the scout chose it), `compat` on a contract path.
    pub(super) fn of(
        p: &Profile,
        (scout, controllers): (Option<&Value>, bool),
        (contract, own): (bool, &[String]),
    ) -> Self {
        let mut called = Vec::new();
        let mut call = |ls: &[&str]| called.extend(ls.iter().map(|l| (*l).to_owned()));
        if calls_for_tests(p, own) {
            call(&["tests"]);
        }
        if production(p, own) || own.iter().any(|f| crate::coverage::is_prose(f)) {
            call(&["intent"]);
        }
        if controllers {
            call(&["reconciler", "failure-windows"]);
        } else if chose(scout, "failure-windows") {
            // A failure window the scout saw outside a controller: a write pair, a retry, a resume.
            call(&["failure-windows"]);
        }
        if contract {
            call(&["compat"]);
        }
        Self {
            whole: p.flagged(|l| l.whole_diff),
            called,
        }
    }

    fn holds(&self, l: &String) -> bool {
        !self.whole.contains(l) || self.called.contains(l)
    }
}

/// The plan cut to `scope`, one round; what it cut named in `light_skipped`.
pub(super) fn trim(scope: &Scope, plan: &mut Plan) {
    let (kept, cut) = plan.lenses.drain(..).partition(|l| scope.holds(l));
    plan.lenses = kept;
    plan.light_skipped = cut;
    plan.max_rounds = 1;
}
