//! A prior the memory set aside before any verifier judged it (its tier `skipped`), reopened this
//! round — its carry-check saw the code around it change, its rule's cover was let go, or its
//! adjudicator found it still there — was never confirmed, so it is no prior to count by its
//! severity (realm @nick/craft, node #847). It goes to this round's verifiers as a finding of its
//! own and holds the verdict only once one confirms it; a run that verifies nothing carries it
//! open, out of the verdict, for the next round to send.
//!
//! So does a finding an INCOMPLETE round's verifiers never judged, when the round after it does not
//! send every lens over the whole range again: the lens that found it is not there to find it twice
//! ([`take_unjudged`]; realm @nick/craft, node #1058).

use serde_json::Value;

use super::{Chain, Fate, PriorFinding};
use crate::memory::SKIPPED;
use crate::verify::{Route, route_in};

/// The marks of the round that set the prior aside (or routed/owed verification), which a
/// finding handed to this round's verifiers does not carry, nor the record's note in its rationale.
const SET_ASIDE_MARKS: [&str; 8] = [
    "tier",
    "verifySkipped",
    "coveredBy",
    "ruleBasis",
    "deferral",
    "setAsideNote",
    crate::verify::ROUTED_SKIP,
    crate::verify::VERIFY_OWED,
];

/// `why` without `note`, the exact text the memory appended to it when it set the finding aside:
/// its first occurrence, which is where it was appended, the rationale before it and every round's
/// mark after it kept whatever their text. A note a later round cut into (its marker trimming
/// `why` inside the note) is no longer there verbatim, and `why` is kept whole: a verifier reading
/// the record's text is a lesser harm than a round's mark lost.
fn without_note(why: &str, note: &str) -> String {
    why.replacen(note, "", 1)
}

/// Whether `fate` and `tier` are those of a prior set aside unverified and reopened.
pub(super) fn reopened_unverified(fate: Fate, tier: &str) -> bool {
    tier == SKIPPED && matches!(fate, Fate::Pending | Fate::StillOpen | Fate::Regressed)
}

/// `p` as a finding of this round, which it is from now on.
fn handed(p: &mut PriorFinding) -> Value {
    let mut f = p.row.finding();
    if let Some(o) = f.as_object_mut() {
        for k in SET_ASIDE_MARKS {
            o.remove(k);
        }
        o.insert(
            "why".into(),
            Value::from(without_note(&p.row.why, &p.row.set_aside_note)),
        );
    }
    p.row.kept.remove(crate::verify::ROUTED_SKIP);
    p.row.kept.remove(crate::verify::VERIFY_OWED);
    p.fate = Fate::Reverify;
    f
}

/// Takes each prior carried unverified that a verifier is owed at this round's depth (`light`) out
/// of `chain`'s priors, as [`take`] does the reopened ones; one its author rejected, justified or
/// deferred since stays carried as they left it.
pub(crate) fn take_unjudged(chain: &mut Chain, light: bool) -> (Vec<Value>, Option<String>) {
    let owed = |p: &&mut PriorFinding| {
        p.fate == Fate::Unverified
            && !p.row.author_set_aside()
            && route_in(&p.row.finding(), light) != Route::Skip
    };
    let out: Vec<Value> = chain.priors.iter_mut().filter(owed).map(handed).collect();
    let note = (!out.is_empty()).then(|| {
        format!(
            "{} finding(s) the INCOMPLETE round before left with no verifier's verdict: sent to this round's verifiers as findings of their own",
            out.len()
        )
    });
    (out, note)
}

/// Takes each reopened prior no verifier judged out of `chain`'s priors, as a finding for this
/// round's verifiers, and the note saying so; `None` when there is none.
pub(crate) fn take(chain: &mut Chain) -> (Vec<Value>, Option<String>) {
    let mut out = Vec::new();
    for p in chain
        .priors
        .iter_mut()
        .filter(|p| reopened_unverified(p.fate, &p.row.tier))
    {
        out.push(handed(p));
    }
    let note = (!out.is_empty()).then(|| {
        format!(
            "{} prior finding(s) the memory set aside before verification were reopened: sent to this round's verifiers as findings of their own, since no verifier ever judged them",
            out.len()
        )
    });
    (out, note)
}

#[cfg(test)]
mod tests;
