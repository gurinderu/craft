//! What a rule's cover of a finding was judged on, as one digest the ledger carries beside the
//! rule's id (realm @nick/craft, node #847): the finding's text and site — its file, title,
//! severity, rule and tool rule — and the rule's own text, scope, lens and tool rule. Its line is
//! left out, which a fix above it moves; its rationale too, which marks and verifiers rewrite.

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::super::{PriorDecision, RecordKind};
use crate::tool::{rule_key, rule_key_of};

/// The digest of finding `f` judged under rule `r`, in lower-case hex.
#[must_use]
pub(crate) fn basis(f: &Value, r: &PriorDecision) -> String {
    let text = |k: &str| crate::js::text(f.get(k));
    let judged = json!({
        "finding": [text("file"), text("title"), text("severity"), text("ruleId"), rule_key(f)],
        "rule": [r.title, r.reason, r.scope, r.lens, rule_key_of(&r.tool_rule)],
    });
    let digest = Sha256::digest(judged.to_string().as_bytes());
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// Whether `r` is known by `id`, its own or the store's.
pub(super) fn named(r: &PriorDecision, id: &str) -> bool {
    !id.is_empty() && std::iter::once(&r.id).chain(&r.stores).any(|a| a == id)
}

/// `f` stamped with the rule `r` that covers it and the digest of what was judged, so the next
/// round of its branch may reuse the cover while neither changed.
#[must_use]
pub(super) fn stamped(f: Value, r: &PriorDecision) -> Value {
    let digest = basis(&f, r);
    let mut f = f;
    if let Some(o) = f.as_object_mut() {
        o.insert("coveredBy".into(), Value::from(r.id.as_str()));
        o.insert("ruleBasis".into(), Value::from(digest));
    }
    f
}

/// Each finding `covered` stamped with the rule among `records` its `priorDecision` names.
pub(in crate::memory) fn stamp_all(covered: Vec<Value>, records: &[PriorDecision]) -> Vec<Value> {
    covered
        .into_iter()
        .map(|f| {
            let id = crate::js::text(f.get("priorDecision"));
            let rule = |r: &&PriorDecision| r.kind == RecordKind::Rule && named(r, &id);
            match records.iter().find(rule) {
                Some(r) => stamped(f, r),
                None => f,
            }
        })
        .collect()
}
