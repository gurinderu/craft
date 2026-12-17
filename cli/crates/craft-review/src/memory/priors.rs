//! The memory applied to a run's findings and to the prior round's (`setAsidePhase` in
//! `integrations/shared/review-set-aside.mjs`; realm @nick/craft, nodes #204, #218, #273): the verified findings and
//! the priors still open are split by the records in hand — the decisions first, the match judge
//! asked about their near misses, then the project rules, the rule judge asked about the findings
//! in their scope — and a deferred prior is held while its question is (`deferralHeld`,
//! `deferralReleased` in `prior-decision-apply.mjs`, the JavaScript the binary replaced). Each judge is a task of its own step: the
//! pairs it is asked about, and the scopes git observed for them, are kept in the run's state when
//! its task is handed out ([`super::Asked`]) and read back with its answer, so git is asked once.

use std::collections::BTreeSet;
use std::path::Path;

use serde_json::Value;

use super::anchor::{Repo, today};
use super::{Memory, PriorDecision, RecordKind, against, apply, before, matching, rules};
use crate::content::ContentError;
use crate::git;
use crate::ledger::{Deferral, LedgerRow};
use crate::report::Tier;
use crate::rereview::{Chain, Fate};
use crate::state::Task;

/// The field a prior carries through the split, naming its place in the chain.
const PRIOR_AT: &str = "priorIndex";
/// The mark of a finding going against a record (`memoryContradicts`).
const CONTRADICTS: &str = "memoryContradicts";
/// The field of a review finding the memory's marks and notes are appended to.
const REVIEW_NOTE: &str = "why";

/// Every id a record is known by: its own and the store's.
fn aliases(d: &PriorDecision) -> impl Iterator<Item = &String> {
    std::iter::once(&d.id).chain(&d.stores)
}

/// Whether a record in hand releases `deferral`: one names its question, by any id it is known
/// by, in a `supersedes:` or `answers:` link. The question's absence never releases it.
fn released(deferral: &Deferral, records: &[PriorDecision]) -> bool {
    let mut ids: BTreeSet<&String> = BTreeSet::from([&deferral.id]);
    for d in records
        .iter()
        .filter(|d| aliases(d).any(|a| *a == deferral.id))
    {
        ids.extend(aliases(d));
    }
    records
        .iter()
        .any(|d| d.supersedes.iter().any(|s| ids.contains(s)))
}

impl Memory {
    /// Whether a `deferred` prior's question still holds it: it carries a deferral, it is not
    /// Critical or High, and no record in hand releases it.
    #[must_use]
    pub fn holds(&self, row: &LedgerRow) -> bool {
        let Some(deferral) = &row.deferral else {
            return false;
        };
        !matching::reraised_by_severity(&row.finding()) && !released(deferral, &self.decisions)
    }

    /// The match judge's task over the findings of `settled` and the priors still open or carried
    /// unverified in `chain` (the engine's `stillOpen`, `regressed` and `unverified` tiers), `None`
    /// when no pair needs it. What it is asked, the scopes git observed for it included, is kept
    /// for [`Memory::apply`].
    ///
    /// # Errors
    /// When its template or schema is missing.
    pub(crate) fn match_task(
        &mut self,
        repo: &Path,
        settled: &[Value],
        chain: &Chain,
        focus: &[String],
    ) -> Result<Option<Task>, ContentError> {
        self.asked.matched = None;
        let (judged, _) = split(pool(settled, chain));
        if self.decisions.is_empty() || judged.is_empty() {
            return Ok(None);
        }
        let check = |ds: &[&PriorDecision]| scope_check(repo, ds);
        let prepared = apply::prepare(&judged, &self.decisions, &check, focus);
        self.asked.matched = Some(prepared.to_keep());
        prepared.task(&judged)
    }

    /// Sets aside what a record answers among the same findings and priors as
    /// [`Memory::match_task`] (its `focus` the same), `answer` the match judge's when it was asked, read against the pairs
    /// and scopes that task kept — its scope checked by git in `repo` only when none was kept; what
    /// it did goes to `notes`. A prior set aside leaves the chain's ledger for the memory's; one
    /// raised again keeps the note why.
    pub(crate) fn apply(
        &mut self,
        repo: &Path,
        settled: &mut Vec<Value>,
        chain: &mut Chain,
        notes: &mut Vec<String>,
        (answer, focus): (Option<&Value>, &[String]),
    ) {
        let kept = self.asked.matched.take();
        // One a lens raised against a record goes against it, set aside by none (node #874).
        let (judged, raised) = split(pool(settled, chain));
        let raised = against::marked(raised, &self.decisions);
        if self.decisions.is_empty() || (judged.is_empty() && raised.is_empty()) {
            return;
        }

        let prepared = if let Some(asked) = &kept {
            apply::prepare_asked(&judged, &self.decisions, asked, focus)
        } else {
            let check = |ds: &[&PriorDecision]| scope_check(repo, ds);
            apply::prepare(&judged, &self.decisions, &check, focus)
        };
        let mut out = apply::apply(judged, &prepared, answer, REVIEW_NOTE);
        // A carried prior kept goes against the record it names, whatever a judge marked.
        out.kept = against::own_marked(std::mem::take(&mut out.kept), &self.decisions);
        out.kept.extend(raised);
        // Beside what the look before verification set aside (realm @nick/craft, node #847).
        let aside = commit(settled, chain, out.kept, out.set_aside);
        self.set_aside.extend(aside);
        notes.extend(out.notes.iter().map(|n| format!("prior decisions: {n}")));
        self.refused.extend(out.refused);
    }

    /// The rule judge's tasks over what the decisions left, none when no finding sits in a rule's
    /// scope. The pairs they are asked about are kept for [`Memory::cover`].
    ///
    /// # Errors
    /// When its template or schema is missing.
    pub(crate) fn rule_tasks(
        &mut self,
        settled: &[Value],
        chain: &Chain,
        focus: &[String],
    ) -> Result<Vec<Task>, ContentError> {
        let (judged, _) = split(pool(settled, chain));
        let pairs = rules::Pairs::new(&judged, &self.decisions, focus);
        self.asked.ruled = Some(pairs.pairs().to_vec());
        pairs.tasks(&judged)
    }

    /// Covers by the project rules what the decisions left, `answers` the rule judges' in their
    /// tasks' order when they were asked, read against the pairs [`Memory::rule_tasks`] kept; a
    /// covered prior leaves the chain's ledger for the memory's, as `covered`.
    pub(crate) fn cover(
        &mut self,
        settled: &mut Vec<Value>,
        chain: &mut Chain,
        notes: &mut Vec<String>,
        (answers, focus): (&[Option<Value>], &[String]),
    ) {
        let kept = self.asked.ruled.take();
        let (judged, raised) = split(pool(settled, chain));
        if !self.decisions.iter().any(|d| d.kind == RecordKind::Rule) || judged.is_empty() {
            return;
        }
        let mut pairs = rules::Pairs::new(&judged, &self.decisions, focus);
        if let Some(asked) = kept {
            pairs.asked(asked);
        }
        // As the engine does: with no rule in force the rules say nothing, superseded ones included.
        if !pairs.any() {
            return;
        }
        let mut out = rules::apply(judged, &pairs, answers, REVIEW_NOTE);
        out.kept.extend(raised);
        // Each cover names its rule and what was judged, for the next round to reuse (node #847).
        let covered = before::stamp_all(out.covered, &self.decisions);
        let covered = commit(settled, chain, out.kept, covered);
        self.set_aside.extend(covered);
        self.rule_notices = out.notices;
        notes.extend(out.notes.iter().map(|n| format!("project rules: {n}")));
    }
}

/// `pool` split by [`against::split`], a prior being one carried from an earlier round.
fn split(pool: Vec<Value>) -> (Vec<Value>, Vec<Value>) {
    against::split(pool, &|f| f.get(PRIOR_AT).is_some())
}

/// What the records are applied to: the findings of `settled` not refuted, then the priors still
/// open or carried unverified in `chain`, each carrying its place in the chain and its mark.
fn pool(settled: &[Value], chain: &Chain) -> Vec<Value> {
    let mut out: Vec<Value> = settled
        .iter()
        .filter(|f| Tier::of(f) != Tier::Refuted)
        .cloned()
        .collect();
    for (i, p) in chain.priors.iter().enumerate() {
        if !(p.gates() || p.fate == Fate::Unverified) {
            continue;
        }
        if let Value::Object(mut f) = p.row.finding() {
            f.insert(PRIOR_AT.into(), Value::from(i));
            if let Some(m) = &p.contradicts {
                f.insert(CONTRADICTS.into(), m.clone());
            }
            out.push(Value::Object(f));
        }
    }
    out
}

/// Puts what a split `kept` back: a finding of this round into `settled` beside the refuted ones,
/// a prior's note and mark onto its row. The findings `aside` are returned without their place,
/// a prior among them set aside in `chain`.
fn commit(
    settled: &mut Vec<Value>,
    chain: &mut Chain,
    kept: Vec<Value>,
    aside: Vec<Value>,
) -> Vec<Value> {
    let refuted: Vec<Value> = settled
        .drain(..)
        .filter(|f| Tier::of(f) == Tier::Refuted)
        .collect();
    for f in kept {
        match take_prior(&f) {
            Some((i, f)) => {
                if let Some(p) = chain.priors.get_mut(i) {
                    f.get("why")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .clone_into(&mut p.row.why);
                    p.contradicts = f.get(CONTRADICTS).cloned();
                }
            }
            None => settled.push(f),
        }
    }
    settled.extend(refuted);
    aside
        .into_iter()
        .map(|f| match take_prior(&f) {
            Some((i, f)) => {
                if let Some(p) = chain.priors.get_mut(i) {
                    p.fate = Fate::SetAside;
                }
                f
            }
            None => f,
        })
        .collect()
}

/// A prior's place in the chain and the finding without it; `None` for a finding of this round.
fn take_prior(f: &Value) -> Option<(usize, Value)> {
    let i = usize::try_from(f.get(PRIOR_AT)?.as_u64()?).ok()?;
    let mut f = f.clone();
    if let Some(o) = f.as_object_mut() {
        o.remove(PRIOR_AT);
    }
    Some((i, f))
}

/// The scope check of `ds`, by git in `repo` (`scopeCheckScript`, run here rather than by an
/// agent): a record whose anchor the repository holds no commit for is missing, with why; one
/// whose scope `git diff --quiet` shows untouched since that commit, the working tree included,
/// and for a pull request's merge on the trunk outside that request before it too, is unchanged.
pub(super) fn scope_check(repo: &Path, ds: &[&PriorDecision]) -> apply::Scope {
    scope_check_on(repo, ds, &today())
}

/// [`scope_check`] with `today` the UTC date; the trunk and the origin resolved once, for the first
/// record that needs them. A record whose base was its pull request's merge is named with it, so
/// a changed scope is said to have changed since that merge; it is unchanged only when its scope
/// also did not change on the trunk outside the pull request before the merge — where the
/// request's branch lacked it, or after the date beside it (`Base::unchanged_outside`) —, and is
/// named apart when it did (realm @nick/craft, node #682).
pub(super) fn scope_check_on(repo: &Path, ds: &[&PriorDecision], today: &str) -> apply::Scope {
    scope_check_in(&Repo::new(repo), ds, today)
}

/// [`scope_check_on`] in `repo`, whose trunk, origin and the merges it finds stay with it for the
/// next to ask (realm @nick/craft, node #874: a record's history reads the same merge).
pub(super) fn scope_check_in(repo: &Repo<'_>, ds: &[&PriorDecision], today: &str) -> apply::Scope {
    let mut out = apply::Scope::default();
    for d in ds {
        let Some(anchor) = d.anchor() else {
            out.missing.insert(d.id.clone());
            continue;
        };
        let base = match anchor.base(repo, today) {
            Err(why) => {
                out.missing.insert(d.id.clone());
                out.why_missing.insert(d.id.clone(), anchor.unusable(why));
                continue;
            }
            Ok(base) => base,
        };
        if let Some(n) = base.pull {
            out.merged.insert(d.id.clone(), n);
        }
        if !git::unchanged_since(repo.path, &base.commit, &d.scope) {
            continue;
        }
        if base.unchanged_outside(repo.path, &d.scope) {
            out.unchanged.insert(d.id.clone());
        } else {
            out.between.insert(d.id.clone());
        }
    }
    out
}
