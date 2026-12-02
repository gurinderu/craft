//! A rule's verdict from the prior round of the branch, reused while nothing it was judged on
//! changed (realm @nick/craft, node #847): a prior carried as covered — its file and the lint
//! configuration unchanged since that round's head — is held once the recall is in, when its rule
//! is still in force and the digest of the finding and the rule is the one judged; else it is
//! let go, kept still open, and the rule judge asked of it again. A candidate repeating a held one
//! word for word adds nothing to judge.

use serde_json::Value;

use super::super::{Memory, PriorDecision, rules};
use super::basis::{basis, named};
use crate::absorbed::base_why;
use crate::ledger::LedgerRow;
use crate::rereview::{Chain, Fate};

/// The rule among `rules` that still covers the prior `row`, as `f`, or why none does.
fn holds<'a>(
    f: &Value,
    row: &LedgerRow,
    rules: &[&'a PriorDecision],
) -> Result<&'a PriorDecision, &'static str> {
    if rules::is_critical(f) {
        return Err("a Critical finding is never covered by a rule");
    }
    let Some(r) = rules.iter().find(|r| named(r, &row.covered_by)) else {
        return Err("its rule is not in force this round (not recalled, superseded or answered)");
    };
    if !rules::candidate(f, r) {
        return Err("the finding is no longer in its rule's scope");
    }
    if basis(f, r) != row.rule_basis {
        return Err("the rule's text or the finding changed since it was judged");
    }
    Ok(r)
}

/// The prior `f` of `row` set aside again under rule `r`, its earlier mark left as it is.
fn reused(f: Value, r: &PriorDecision, row: &LedgerRow) -> Value {
    let tier = if row.tier.is_empty() {
        "confirmed"
    } else {
        &row.tier
    };
    let how = format!(
        "covered by rule {} in the prior round, reused — the finding, its file, the rule and the lint configuration unchanged since; no adjudicator or rule judge spent",
        r.id
    );
    let mut f = f;
    if let Some(o) = f.as_object_mut() {
        for (k, v) in [
            ("priorTier", tier),
            ("priorDecision", &r.id),
            ("priorKind", "rule"),
            ("priorMatch", &how),
            ("ruleTitle", &r.title),
            ("coveredBy", &r.id),
        ] {
            o.insert(k.into(), Value::from(v));
        }
    }
    f
}

/// Whether `f` repeats, word for word, a prior held as covered this round.
pub(super) fn repeats_covered(f: &Value, rules: &[&PriorDecision], chain: &Chain) -> bool {
    chain
        .priors
        .iter()
        .filter(|p| p.fate == Fate::SetAside && !p.row.covered_by.is_empty())
        .any(|p| {
            rules
                .iter()
                .find(|r| named(r, &p.row.covered_by))
                .is_some_and(|r| basis(f, r) == p.row.rule_basis)
        })
}

impl Memory {
    /// Settles each prior carried as covered once the recall is in: held under its rule, set
    /// aside again; else let go, still open. Returns the notes.
    pub(crate) fn hold_covered(&mut self, chain: &mut Chain) -> Vec<String> {
        let (rules, _) = rules::active(&self.decisions);
        let (mut held, mut notes) = (0, Vec::new());
        for p in chain.priors.iter_mut().filter(|p| p.fate == Fate::Covered) {
            let f = p.row.finding();
            match holds(&f, &p.row, &rules) {
                Ok(r) => {
                    self.set_aside.push(reused(f, r, &p.row));
                    p.fate = Fate::SetAside;
                    held += 1;
                }
                Err(why) => {
                    notes.push(format!("project rules: the prior round's cover of {}:{} by rule {} no longer holds — {why}: kept still open, the rule judge asked again", p.row.file, p.row.line, p.row.covered_by));
                    p.row.why = format!(
                        "{} (its project rule's cover no longer holds: {why})",
                        base_why(&p.row.why)
                    );
                    p.row.disposition = "open".into();
                    p.row.covered_by.clear();
                    p.row.rule_basis.clear();
                    p.fate = Fate::StillOpen;
                }
            }
        }
        if held > 0 {
            notes.insert(0, format!("project rules: {held} prior finding(s) a rule covered in the prior round stay covered — the finding, its file, the rule and the lint configuration unchanged since that round's head; no adjudicator or rule judge spent on them"));
        }
        notes
    }
}
