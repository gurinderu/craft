//! What the rounds of a chain covered, as each finished one files it in its link: how far back they
//! read, how closely, and the verdict they came to. A run nothing changed before inherits that
//! verdict only when it asks for no more (realm @nick/craft, node #1054).

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::ledger::LedgerRow;
use crate::prompts::ReScope;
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
    /// The mechanical gate, one that came out unknown included, and the mutants beside it.
    pub gate: bool,
    pub mutants: bool,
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
            (asked.mutants && !self.mutants, "without the mutants"),
        ];
        let flag = flags.iter().find(|(short, _)| *short);
        flag.map(|(_, how)| (*how).to_owned())
            .or_else(|| without("extra", &asked.extra, &self.extra))
            .or_else(|| without("optional", &asked.optional, &self.optional))
    }

    /// The weaker of this depth and `other`: a round over fix commits reads them alone, so its
    /// chain is read no more closely than its shallowest round.
    fn weakest(mut self, other: &Self) -> Self {
        self.light |= other.light;
        self.strict &= other.strict;
        self.all_lenses &= other.all_lenses;
        self.unit_scope &= other.unit_scope;
        self.gate &= other.gate;
        self.mutants &= other.mutants;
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
    fn reached(run: &RunState) -> Option<Self> {
        let mut d = run.chain.depth.clone()?;
        if run.exit.is_some() {
            d.extra.clear();
            d.optional.clear();
            d.gate = false;
            d.mutants = false;
            return Some(d);
        }
        d.gate &= run.gate.skipped.is_empty();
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

/// What a chain's rounds covered up to one of them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Covered {
    /// The commit they read from.
    pub merge_base: String,
    pub depth: Depth,
    /// One of them read uncommitted changes, so what those hid of its commit no round read.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub dirty: bool,
    pub verdict: String,
    /// The digest of the round's ledger as it filed it, which an edit of a row no longer matches.
    pub ledger: String,
}

impl Covered {
    /// What the finished `run` covered with its ledger and `verdict`: its own range on a first
    /// review or a re-scan; over fix commits, the chain's, at the weakest of its rounds' depths —
    /// or the fixes alone, when the round before did not say what it covered.
    #[must_use]
    pub fn of(run: &RunState, verdict: &str) -> Option<Self> {
        let mut own = Self {
            merge_base: run.diff.merge_base.clone(),
            depth: Depth::reached(run)?,
            dirty: run.diff.dirty,
            verdict: verdict.to_owned(),
            ledger: digest(&run.chain.ledger),
        };
        let Some(prior) = continued(run) else {
            return Some(own);
        };
        match &prior.covered {
            Some(before) => {
                own.merge_base.clone_from(&before.merge_base);
                own.depth = own.depth.weakest(&before.depth);
                own.dirty |= before.dirty;
            }
            None => prior.read_from().clone_into(&mut own.merge_base),
        }
        Some(own)
    }

    /// What the rounds before the unfinished `run` covered, which the round that reads its commits
    /// again goes on from; `None` for one that read the whole branch or a first delta.
    #[must_use]
    pub fn before(run: &RunState) -> Option<Self> {
        continued(run)?.covered.clone()
    }
}

/// The round `run` reads on from, when it reads only the commits since it.
fn continued(run: &RunState) -> Option<&crate::rereview::PriorRun> {
    let prior = run.chain.prior.as_ref();
    prior.filter(|_| run.context.re_review == ReScope::Fixes)
}

/// The digest of `value` as JSON.
fn hash(value: &impl Serialize) -> String {
    let text = serde_json::to_string(value).unwrap_or_default();
    let bytes = Sha256::digest(text.as_bytes());
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The digest of a round's `ledger`.
#[must_use]
pub fn digest(ledger: &[LedgerRow]) -> String {
    hash(&ledger)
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
    hash(&(lenses, allowed))
}

#[cfg(test)]
mod tests;
