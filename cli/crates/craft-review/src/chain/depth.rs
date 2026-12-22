//! How closely a run is asked to read, and how closely a round did (realm @nick/craft, node
//! #1054).

use serde::{Deserialize, Serialize};

use crate::gate::mutants::Answer;
use crate::state::RunState;

/// How closely a run is asked to read, and a round read: the depth, the lenses and the checks.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Depth {
    pub light: bool,
    pub strict: bool,
    pub all_lenses: bool,
    pub unit_scope: bool,
    /// The digest of the reviewer's profile's choice of lenses, [`MIXED`] over rounds that differ.
    pub composition: String,
    /// The extra lenses named, never those a light pass discovers for itself.
    pub extra: Vec<String>,
    pub optional: Vec<String>,
    /// The mechanical gate, one that came out unknown included.
    pub gate: bool,
    /// The seconds the mutants beside it may take, 0 without them. Mutants that gave their whole
    /// answer reached any budget; ones cut short, the budget they had and no longer one; ones that
    /// tested nothing, none.
    pub mutants: u64,
}

/// The composition of rounds that did not share one: no run's own.
const MIXED: &str = "mixed";

impl Depth {
    /// What `asked` asks that this depth did not reach, as a reason says it; `None` when nothing.
    #[must_use]
    pub fn short_of(&self, asked: &Self) -> Option<String> {
        let composed = self.all_lenses || self.composition == asked.composition;
        let flags = [
            (self.light && !asked.light, "at light depth"),
            (asked.strict && !self.strict, "without strict mode"),
            (asked.all_lenses && !self.all_lenses, "without every lens"),
            (asked.unit_scope && !self.unit_scope, "outside unit mode"),
            (!composed, "with another choice of lenses"),
            (asked.gate && !self.gate, "without the mechanical gate"),
            (
                asked.mutants > 0 && self.mutants == 0,
                "without the mutants",
            ),
            (
                asked.mutants > self.mutants,
                "with mutants cut short on a smaller budget",
            ),
        ];
        let flag = flags.iter().find(|(short, _)| *short);
        flag.map(|(_, how)| (*how).to_owned())
            .or_else(|| without("extra", &asked.extra, &self.extra))
            .or_else(|| without("optional", &asked.optional, &self.optional))
    }

    /// The weaker of this depth and `other`: a round over fix commits reads them alone, so its
    /// chain is read no more closely than its shallowest round.
    pub(super) fn weakest(mut self, other: &Self) -> Self {
        self.light |= other.light;
        self.strict &= other.strict;
        self.all_lenses &= other.all_lenses;
        self.unit_scope &= other.unit_scope;
        self.gate &= other.gate;
        self.mutants = self.mutants.min(other.mutants);
        if self.composition != other.composition {
            self.composition = MIXED.into();
        }
        self.extra.retain(|e| other.extra.contains(e));
        self.optional.retain(|o| other.optional.contains(o));
        self
    }

    /// How closely the finished `run` read, of what it was asked: nothing past its start for one
    /// that ended before its lenses, and no named lens that failed. `None` for a run started
    /// before its ask was kept.
    pub(super) fn reached(run: &RunState) -> Option<Self> {
        let mut d = run.chain.depth.clone()?;
        // The period may have lowered the depth asked (realm @nick/craft, node #1057).
        d.light |= run.light;
        if run.exit.is_some() {
            d.extra.clear();
            d.optional.clear();
            d.gate = false;
            d.mutants = 0;
            return Some(d);
        }
        d.gate &= run.gate.skipped.is_empty();
        d.mutants = match (d.mutants, run.gate.mutants.answer) {
            (0, _) | (_, Answer::Nothing) => 0,
            (budget, Answer::Part) => budget,
            (_, Answer::Whole) => u64::MAX,
        };
        d.extra
            .retain(|e| !run.extra.failed.iter().any(|f| f.agent == *e));
        for ran in &run.extra.ran {
            if !d.extra.contains(ran) {
                d.extra.push(ran.clone());
            }
        }
        Some(d)
    }
}

/// The first of the `kind` lenses `asked` that is not among `ran`, as a reason names it.
fn without(kind: &str, asked: &[String], ran: &[String]) -> Option<String> {
    let missing = asked.iter().find(|a| !ran.contains(a))?;
    Some(format!("without the {kind} lens `{missing}`"))
}

/// The digest of the reviewer's profile's choice of lenses: each one's state and the allowed list,
/// whatever their order.
#[must_use]
pub fn composition(
    lenses: &[(String, crate::composition::State)],
    allowed: Option<&[String]>,
) -> String {
    let mut lenses: Vec<_> = lenses.iter().collect();
    lenses.sort_by(|a, b| a.0.cmp(&b.0));
    let mut allowed = allowed.map(<[String]>::to_vec);
    if let Some(a) = &mut allowed {
        a.sort();
    }
    super::hash(&(lenses, allowed))
}

#[cfg(test)]
pub(super) mod tests;
