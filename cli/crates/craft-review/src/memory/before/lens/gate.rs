//! Why the binary does not take a lens's set-aside (realm @nick/craft, node #874): a lens only
//! narrows what the memory allows, so its set-aside stands only where the record would set the
//! finding aside without it.

use serde_json::Value;

use crate::js::text;
use crate::memory::apply::{Scope, reraise_reason};
use crate::memory::matching::{self, SURE_WINDOW};
use crate::memory::slot::{Slot, shows_reason_whole, shows_title_whole};
use crate::memory::{PriorDecision, RecordKind, against, rules};

/// Why a set-aside goes back to verification, and whether that is a question for the owner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Back {
    pub why: String,
    pub owner: bool,
}

impl Back {
    fn because(why: String) -> Self {
        Self { why, owner: false }
    }
}

/// What the gates read beside each set-aside: the records, their scope check, the slot the lenses
/// were handed, and the findings that go on to verification.
pub(super) struct Gates<'a> {
    pub records: &'a [PriorDecision],
    pub scope: &'a Scope,
    pub slot: &'a Slot,
    pub kept: &'a [Value],
}

/// The record of `records` known by `id`.
pub(super) fn record<'a>(records: &'a [PriorDecision], id: &str) -> Option<&'a PriorDecision> {
    records
        .iter()
        .find(|d| !id.is_empty() && (d.id == id || d.stores.iter().any(|s| s == id)))
}

/// Whether some lens raised `f` against record `d`: the same file, the line within the sure window.
fn raised_against(kept: &[Value], f: &Value, d: &PriorDecision) -> bool {
    let line = |v: &Value| v.get("line").and_then(Value::as_u64).unwrap_or(0);
    kept.iter().any(|k| {
        against::record_of(k).is_some_and(|id| id == d.id || d.stores.iter().any(|s| s == id))
            && text(k.get("file")) == text(f.get("file"))
            && line(k).abs_diff(line(f)) <= SURE_WINDOW
    })
}

/// Why record `d` could not set `f` aside on its own: by severity and scope for a decision or a
/// deferral (nodes #602, #184, #676, #682), by its scope, its lens and severity for a rule (#273);
/// and, but for a human's decision, when a harm it claims could let verification raise it to High,
/// as the look before verification refuses it (node #868).
fn memory_refuses(f: &Value, d: &PriorDecision, scope: &Scope) -> String {
    if !matching::human_decision(d) && crate::harm::raise::may_be_must_fix(f) {
        return format!(
            "a harm it claims could let verification raise it to High, and record {} is not a human's decision",
            d.id
        );
    }
    match d.kind {
        RecordKind::Rule if !rules::candidate(f, d) => {
            format!("the finding lies outside rule {}'s scope or lens", d.id)
        }
        RecordKind::Rule if matching::reraised_by_rank(f, d) => {
            "a Critical or High finding is never set aside by a lens on a rule".into()
        }
        RecordKind::Rule => String::new(),
        RecordKind::Question if !d.deferred => {
            format!("question {} records no deferral — context only", d.id)
        }
        RecordKind::Decision | RecordKind::Question => reraise_reason(f, d, scope),
    }
}

/// The record `item` names, when its lens's prompt showed it — not withheld, not another slice's,
/// not superseded — and the finding's file lies in its scope, as any match of a record needs
/// (realm @nick/craft, nodes #874, #230); else why the set-aside goes back.
fn handed<'a>(item: &Value, f: &Value, g: &Gates<'a>) -> Result<&'a PriorDecision, Back> {
    let id = text(item.get("record"));
    let Some(d) = record(g.records, &id) else {
        return Err(Back::because(format!(
            "it names record `{id}`, which this run does not hold"
        )));
    };
    let shown = item.get(super::SHOWN).and_then(Value::as_array);
    if !shown
        .into_iter()
        .flatten()
        .any(|s| s.as_str() == Some(&d.id))
    {
        return Err(Back::because(format!(
            "record {} was not shown to its lens (withheld, shown to another slice, or not handed to the lenses)",
            d.id
        )));
    }
    let file = text(f.get("file"));
    if !matching::in_scope(&file, &d.scope) {
        return Err(Back::because(format!(
            "its file `{file}` lies outside record {}'s scope `{}`",
            d.id, d.scope
        )));
    }
    Ok(d)
}

/// Whether the set-aside `item` of the finding `f` stands; else why it goes back to verification.
pub(super) fn check(item: &Value, f: &Value, g: &Gates<'_>) -> Result<(), Back> {
    let d = handed(item, f, g)?;
    if !shows_title_whole(&d.title) {
        return Err(Back::because(format!(
            "record {}'s title is longer than its lens was shown — a lens sets nothing aside on a title it saw cut; a judge reads it whole up to {} chars, and past that none is handed it",
            d.id,
            crate::memory::judge::TITLE_MAX
        )));
    }
    if !shows_reason_whole(&d.reason) {
        return Err(Back::because(format!(
            "record {}'s reason is longer than its lens was shown — a lens sets nothing aside on a reason it saw cut; verification and the record's own matching decide it instead (no judge reads a record's reason)",
            d.id
        )));
    }
    let holds = item.get("groundHolds").and_then(Value::as_bool) == Some(true);
    let at = text(item.get("groundCheckedAt"));
    if !holds || at.trim().is_empty() {
        return Err(Back::because(format!(
            "its lens did not show record {}'s ground holding at a file:line it opened",
            d.id
        )));
    }
    if raised_against(g.kept, f, d) {
        return Err(Back::because(format!(
            "another lens raised it against record {} — raising wins",
            d.id
        )));
    }
    let refused = memory_refuses(f, d, g.scope);
    if !refused.is_empty() {
        return Err(Back::because(refused));
    }
    let claim = text(item.get("intent").and_then(|i| i.get("claim")));
    let shown = g.slot.record(&d.id).is_some_and(|r| r.history.known);
    if !claim.trim().is_empty() && !shown {
        return Err(Back {
            why: owner_line(&d.id),
            owner: true,
        });
    }
    Ok(())
}

/// The question for the owner of a record whose intent the history cannot show.
pub(super) fn owner_line(id: &str) -> String {
    format!(
        "record {id} rests on an intent the history cannot show — owner: confirm, or re-record with `Links:`"
    )
}
