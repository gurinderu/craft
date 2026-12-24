//! How closely a run is asked to read and by what, and how a round did (realm @nick/craft, node
//! #1054).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::gate::mutants::Answer;
use crate::state::RunState;

/// How closely a run is asked to read, and a round read: the depth, the lenses and the checks, which
/// a round must reach, and what else decides its reading, which must be the same.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Depth {
    pub light: bool,
    pub strict: bool,
    pub all_lenses: bool,
    pub unit_scope: bool,
    /// The extra lenses named, never those a light pass discovers for itself.
    pub extra: Vec<String>,
    pub optional: Vec<String>,
    /// The mechanical gate, red or green: one a track of which came out unknown is none.
    pub gate: bool,
    /// The seconds the mutants beside it may take, 0 without them. Mutants that gave their whole
    /// answer reached any budget; ones cut short, the budget they had and no longer one; ones that
    /// tested nothing, none.
    pub mutants: u64,
    /// Every integration point the reviewer's profile names had its source, and the profile could be
    /// read: a round without one judged another system unseen. With no point it has them all.
    pub sources: bool,
    /// Asked, there is a code graph to ask, one the profile records as answering or, when it records
    /// none, one there now; read, a graph answered all a later run of the round's commit would get
    /// of it ([`crate::consumers::Consumers::graph_answered`]), never so of a round that had none.
    pub graph: bool,
    /// The round was stopped and resumed: another host, other models or another version of craft may
    /// have read the rest of it than `same` names, the ones it was started by.
    pub resumed: bool,
    /// What must be the same, by how a reason says it was not: each one's digest, [`MIXED`] over
    /// rounds that differ.
    pub same: BTreeMap<String, String>,
}

/// The digest of what rounds did not share: no run's own.
const MIXED: &str = "mixed";
/// The reviewer's profile's choice of lenses in [`Depth::same`], which rounds that ran every lens
/// met whatever it is.
pub const LENSES: &str = "with another choice of lenses in the reviewer's profile";

impl Depth {
    /// What `asked` asks that this depth did not reach, as a reason says it; `None` when nothing.
    #[must_use]
    pub fn short_of(&self, asked: &Self) -> Option<String> {
        let flags = [
            (self.light && !asked.light, "at light depth"),
            (asked.strict && !self.strict, "without strict mode"),
            (asked.all_lenses && !self.all_lenses, "without every lens"),
            (asked.unit_scope && !self.unit_scope, "outside unit mode"),
            (
                asked.gate && !self.gate,
                "without the mechanical gate, or with one that established nothing",
            ),
            (
                asked.mutants > 0 && self.mutants == 0,
                "without the mutants",
            ),
            (
                asked.mutants > self.mutants,
                "with mutants cut short on a smaller budget",
            ),
            (
                asked.sources && !self.sources,
                "without the sources of an integration point it asked for",
            ),
            (
                asked.graph && !self.graph,
                "without an answer of the code graph",
            ),
        ];
        let flag = flags.iter().find(|(short, _)| *short);
        flag.map(|(_, how)| (*how).to_owned())
            .or_else(|| without("extra", &asked.extra, &self.extra))
            .or_else(|| without("optional", &asked.optional, &self.optional))
    }

    /// How `asked` is to be read otherwise than this was, as a reason says it; `None` when nothing
    /// that must be the same differs.
    #[must_use]
    pub fn unlike<'a>(&self, asked: &'a Self) -> Option<&'a str> {
        let met = |how: &str| self.all_lenses && how == LENSES;
        let mut others = asked
            .same
            .iter()
            .filter(|(how, by)| self.same.get(*how) != Some(by));
        let how = others.find(|(how, _)| !met(how));
        how.map(|(how, _)| how.as_str())
    }

    /// The weaker of this depth and `other`: a round over fix commits reads them alone, so its
    /// chain is read no more closely than its shallowest round.
    pub(super) fn weakest(mut self, other: &Self) -> Self {
        self.light |= other.light;
        self.strict &= other.strict;
        self.all_lenses &= other.all_lenses;
        self.unit_scope &= other.unit_scope;
        self.gate &= other.gate;
        self.sources &= other.sources;
        self.graph &= other.graph;
        self.resumed |= other.resumed;
        self.mutants = self.mutants.min(other.mutants);
        for (how, by) in &mut self.same {
            if other.same.get(how) != Some(by) {
                MIXED.clone_into(by);
            }
        }
        self.extra.retain(|e| other.extra.contains(e));
        self.optional.retain(|o| other.optional.contains(o));
        self
    }

    /// This depth asked of the lenses the plans send alone: the gate, its mutants and the extra
    /// lenses run whole in every round, so no earlier round answers for them.
    pub(crate) fn of_lenses(mut self) -> Self {
        self.gate = false;
        self.mutants = 0;
        self.extra.clear();
        self
    }

    /// This depth asked of the lenses' reading alone, by what the caller names: how closely, and
    /// by which lenses. Left out is what a round with nothing but a rebase never has (the gate, its
    /// mutants), what an earlier round could not get, and by what else it read (realm @nick/craft,
    /// node #1059).
    pub(crate) fn of_reading(mut self) -> Self {
        self.gate = false;
        self.mutants = 0;
        self.sources = false;
        self.graph = false;
        self.same.retain(|how, _| how == LENSES);
        self
    }

    /// The depth of a round that read at this one and leaned on lens reads made at `before`: the
    /// weaker of the two, but for what [`Self::of_lenses`] leaves to the round itself.
    pub(crate) fn leaning_on(self, before: &Self) -> Self {
        let (gate, mutants, extra) = (self.gate, self.mutants, self.extra.clone());
        Self {
            extra,
            gate,
            mutants,
            ..self.weakest(before)
        }
    }

    /// How closely the finished `run` read, of what it was asked: nothing past its start for one
    /// that ended before its lenses, and no named lens that failed. `None` for a run started
    /// before its ask was kept.
    pub(crate) fn reached(run: &RunState) -> Option<Self> {
        let mut d = run.chain.depth.clone()?;
        // The period may have lowered the depth asked (realm @nick/craft, node #1057).
        d.light |= run.light;
        d.graph = run.context.consumers.graph_answered();
        if run.exit.is_some() {
            d.extra.clear();
            d.optional.clear();
            d.gate = false;
            d.mutants = 0;
            return Some(d);
        }
        d.gate &= run.gate.answered();
        d.sources &= run.context.sources.all_prepared();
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

/// The reviewer's profile's choice of lenses: each one's state and the allowed list, whatever their
/// order.
#[must_use]
pub fn lens_choice<'a>(
    lenses: &'a [(String, crate::composition::State)],
    allowed: Option<&'a [String]>,
) -> impl Serialize + use<'a> {
    let mut lenses: Vec<_> = lenses.iter().collect();
    lenses.sort_by(|a, b| a.0.cmp(&b.0));
    let mut allowed: Option<Vec<_>> = allowed.map(|a| a.iter().collect());
    if let Some(a) = &mut allowed {
        a.sort();
    }
    (lenses, allowed)
}

#[cfg(test)]
pub(super) mod tests;
