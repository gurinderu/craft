//! A finished pass as its report and record say it: what it read, its findings settled, which of
//! them no verifier judged and which are held apart.

use craft_review::settle::Tier;
use serde_json::Value;

/// A finished pass of an audit, as its report and record say it.
#[derive(Debug, Clone, PartialEq)]
pub struct Summary {
    pub verdict: String,
    /// The paths no answered lens job read, in order.
    pub unread: Vec<String>,
    /// Every lens job the scout's parts need, and how many of them answered.
    pub jobs: usize,
    pub answered: usize,
    /// Every finding settled, in pool order.
    pub settled: Vec<Value>,
    /// Where in `settled` the findings no verifier judged though one must ([`crate::pool::unjudged`]).
    pub unjudged: Vec<usize>,
    /// The lenses of each profile with files that the audit does not run.
    pub left: Vec<(String, Vec<String>)>,
    /// What the mechanical gate says of the verdict.
    pub gate: GateSaid,
    /// What each dimension came to (realm @nick/craft, node #774).
    pub dimensions: Vec<crate::dimensions::Said>,
    /// What this craft cannot run of what the run planned (realm @nick/craft, #714).
    pub gone: super::gone::Gone,
}

/// What the mechanical gate says of a pass's verdict (realm @nick/craft, nodes #759, #487).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GateSaid {
    /// Whether the gate was red, so no lens ran: read off its exit.
    pub red: bool,
    /// The red gate's line that ended the pass before any lens, or why a gate left unknown holds
    /// the verdict at Warning; `None` when it holds nothing.
    pub line: Option<String>,
    /// The lenses of each profile no agent ran because the gate was red, in job order; none when
    /// it was not.
    pub not_run: Vec<(String, Vec<String>)>,
}

impl GateSaid {
    /// Whether the gate was red, so no lens ran.
    #[must_use]
    pub const fn red(&self) -> bool {
        self.red
    }
}

impl Summary {
    /// How many findings are confirmed, suspected, refuted and unverified, in that order.
    #[must_use]
    pub fn tiers(&self) -> [usize; 4] {
        let mut n = [0; 4];
        for f in &self.settled {
            let at = match Tier::of(f) {
                Tier::Confirmed => 0,
                Tier::Suspected => 1,
                Tier::Refuted => 2,
                Tier::Unverified => 3,
            };
            if let Some(c) = n.get_mut(at) {
                *c += 1;
            }
        }
        n
    }

    /// Whether `settled[i]` is held apart: unverified at Low or Info, and never a verifier's to
    /// judge — one its harm capped there after its lens rated it Medium or above is unjudged.
    fn holds(&self, i: usize, f: &Value) -> bool {
        craft_review::report::unverified::held(f)
            && !self.unjudged.contains(&i)
            && !self.gone.unverifiable.contains(&i)
    }

    /// The unverified findings at Low and Info, held apart.
    #[must_use]
    pub fn held(&self) -> Vec<&Value> {
        self.settled
            .iter()
            .enumerate()
            .filter(|(i, f)| self.holds(*i, f))
            .map(|(_, f)| f)
            .collect()
    }

    /// The findings the report lists, every one not held apart, in pool order.
    #[must_use]
    pub fn listed(&self) -> Vec<&Value> {
        self.settled
            .iter()
            .enumerate()
            .filter(|(i, f)| !self.holds(*i, f))
            .map(|(_, f)| f)
            .collect()
    }

    /// Whether the pass left something to resume: a file unread, a finding unjudged, or a
    /// dimension that did not run though it could.
    #[must_use]
    pub fn incomplete(&self) -> bool {
        !self.unread.is_empty() || !self.unjudged.is_empty() || self.dimension_open()
    }

    /// How many of the audited files no lens read: those unread, and those only a lens this craft
    /// no longer ships was to read.
    #[must_use]
    pub fn not_read(&self) -> usize {
        let mut all: Vec<&String> = self.unread.iter().collect();
        for f in self.gone.lenses.iter().flat_map(|g| &g.files) {
            if !all.contains(&f) {
                all.push(f);
            }
        }
        all.len()
    }

    /// Whether a dimension did not run though it could: it holds an Approve at Warning.
    #[must_use]
    pub fn dimension_open(&self) -> bool {
        self.dimensions.iter().any(crate::dimensions::Said::open)
    }

    /// Missing tools hold Warning even when another attempt would not help.
    #[must_use]
    pub fn dimension_warning(&self) -> bool {
        self.dimensions
            .iter()
            .any(crate::dimensions::Said::holds_warning)
    }
}
