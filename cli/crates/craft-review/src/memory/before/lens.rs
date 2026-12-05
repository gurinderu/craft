//! The lenses' set-asides judged before verification (realm @nick/craft, nodes #874, #868): a
//! finding a lens set aside on a record's ground it checked leaves the pool with the tier
//! `skipped` (#867), under its own section, when the record would set it aside without the lens;
//! otherwise it goes to verification as that lens's finding, with why. One resting on an intent
//! its record's history cannot show is also a question for the owner.

mod gate;
mod section;
mod take;
#[cfg(test)]
mod tests;

use std::path::Path;

use serde_json::{Value, json};

use super::mark;
use crate::memory::slot::Slot;
use crate::memory::{Memory, PriorDecision, RecordKind, apply, priors, rules};
use crate::rounds::key;

pub(in crate::memory) use section::{is_lens_aside, owner_section, section};

/// The field a set-aside taken from a lens carries: its lens, where the ground was checked, and
/// the intent with what it was checked against.
pub(in crate::memory) const LENS_ASIDE: &str = "lensAside";
/// The field a lens's set-aside is kept with naming the records its lens's prompt showed.
const SHOWN: &str = "shownRecords";

/// `f` set aside by `d` on `item`, a lens's set-aside.
fn taken(f: &Value, d: &PriorDecision, item: &Value) -> Value {
    let lens = crate::js::text(item.get("lens"));
    let at = crate::js::text(item.get("groundCheckedAt"));
    let why = format!(
        "set aside by the {lens} lens on record {}'s ground, checked at {at} — no verifier spent",
        d.id
    );
    let g = if d.kind == RecordKind::Rule {
        // Named under its rule, with no digest of a judge's ruling: the next round does not carry
        // a lens's say-so as a cover the rule judge gave (realm @nick/craft, nodes #868, #874).
        let mut g = rules::covered_as(f, d, &why, "why");
        if let Some(o) = g.as_object_mut() {
            o.insert("coveredBy".into(), Value::from(d.id.as_str()));
        }
        g
    } else {
        apply::set_aside(f, d, &format!("checked by the {lens} lens"), "why")
    };
    let mut g = mark::skipped(f, g, &why);
    if let Some(o) = g.as_object_mut() {
        let intent = item.get("intent").cloned().unwrap_or(json!({}));
        let aside = json!({"lens": lens, "groundCheckedAt": at, "intent": intent});
        o.insert(LENS_ASIDE.into(), aside);
    }
    g
}

impl Memory {
    /// Judges what the lenses set aside, `slot` what they were handed, each record's scope checked
    /// by git in `repo`: what stands leaves for the memory's sections, the rest joins `kept`, the
    /// findings going on to verification. Returns the run's notes on it.
    pub(crate) fn lens_set_aside(
        &mut self,
        repo: &Path,
        kept: &mut Vec<Value>,
        slot: &Slot,
    ) -> Vec<String> {
        let items = std::mem::take(&mut self.lens_aside);
        if items.is_empty() {
            return Vec::new();
        }
        let ids: Vec<&PriorDecision> = items
            .iter()
            .filter_map(|i| gate::record(&self.decisions, &crate::js::text(i.get("record"))))
            .collect();
        let scope = priors::scope_check(repo, &ids);
        let (mut aside, mut back, mut twice) = (Vec::new(), Vec::new(), 0);
        let mut seen: Vec<String> = self.set_aside.iter().chain(kept.iter()).map(key).collect();
        for item in &items {
            // At the severity its lens filed, as the look before verification judges a finding
            // (`decided`): no harm cap, which strict mode spares a maintainability finding and
            // which would let a lens set aside a High no record alone may (realm @nick/craft,
            // nodes #868, #602).
            let f = item.get("finding").cloned().unwrap_or_default();
            if seen.contains(&key(&f)) {
                twice += 1;
                continue;
            }
            seen.push(key(&f));
            let g = gate::Gates {
                records: &self.decisions,
                scope: &scope,
                slot,
                kept,
            };
            match gate::check(item, &f, &g) {
                Ok(()) => {
                    let id = crate::js::text(item.get("record"));
                    let d = gate::record(&self.decisions, &id)
                        .cloned()
                        .unwrap_or_default();
                    aside.push(taken(&f, &d, item));
                }
                Err(b) => {
                    let note = format!(
                        "a lens set this aside, sent back to verification: {}",
                        b.why
                    );
                    if b.owner && !self.owner_questions.contains(&b.why) {
                        self.owner_questions.push(b.why.clone());
                    }
                    back.push(apply::noted(&f, "why", &note, &[]));
                }
            }
        }
        let note = format!(
            "lens set-asides: {} given, {} set aside on a checked ground, {} sent back to verification, {twice} already among the findings",
            items.len(),
            aside.len(),
            back.len()
        );
        self.set_aside.extend(aside);
        kept.extend(back);
        vec![note]
    }
}
