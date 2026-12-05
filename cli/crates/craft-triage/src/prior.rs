//! A prior run's ledger, passed back in for an idempotent re-run: a settled verdict is carried
//! rather than judged again; never one nothing judged nor one the sift set aside.

use std::collections::BTreeMap;

use craft_store::js::{Js, JsString, Obj};

use crate::field;
use crate::ledger::{Row, UNJUDGED_MARKER};
use crate::sift::SIFT_MARK;

/// The prior ledger by stable id, as `ledgerById`: an entry read only as far as it is an object,
/// its id, verdict and reason as `String()` writes them (a missing or null verdict and reason
/// ''), every UTF-16 code unit kept, so two ids apart only in an unpaired surrogate stay apart;
/// `sifted` true only when it is `true`; a later entry under one id replaces an earlier one.
#[must_use]
pub fn ledger_by_id(entries: &[Js]) -> BTreeMap<JsString, Row> {
    let mut by_id = BTreeMap::new();
    for e in entries {
        let Some(x) = e.as_obj() else { continue };
        let id = field::js_text(x, "stable_id");
        let row = Obj::new()
            .with("stable_id", Js::Str(id.clone()))
            .with("verdict", Js::Str(field::or_empty_text(x, "verdict")))
            .with("reason", Js::Str(field::or_empty_text(x, "reason")))
            .with("sifted", Js::Bool(x.get("sifted") == Some(&Js::Bool(true))));
        by_id.insert(id, Row(row));
    }
    by_id
}

/// The prior ledger's row for `id` when it settled the finding: a `reject`, `defer` or
/// `needs-decision` some agent judged; never one marked unjudged nor one the sift set aside.
#[must_use]
pub fn settled_prior<'a>(prior: &'a BTreeMap<JsString, Row>, id: &JsString) -> Option<&'a Row> {
    let p = prior.get(id)?;
    let reason = p.0.text_units("reason");
    if !["reject", "defer", "needs-decision"].contains(&p.verdict().as_ref())
        || reason.contains(UNJUDGED_MARKER)
        || field::truthy(&p.0, "sifted")
        || reason.contains(SIFT_MARK)
    {
        return None;
    }
    Some(p)
}

/// The settled row a finding under `id` carries: its own; else, for a thread's finding whose
/// plain id `base` no other finding of the batch shares (`sole`), the row a ledger written
/// before thread ids were in the id keeps under `base` — never one old verdict onto two threads
/// (realm @nick/craft, node #887).
#[must_use]
pub fn carried_prior<'a>(
    prior: &'a BTreeMap<JsString, Row>,
    id: &JsString,
    base: &JsString,
    sole: bool,
) -> Option<&'a Row> {
    settled_prior(prior, id).or_else(|| {
        if sole && id != base {
            settled_prior(prior, base)
        } else {
            None
        }
    })
}

#[cfg(test)]
mod tests;
