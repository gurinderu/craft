//! A finding a lens raised against a record (`againstRecord`): the record's ground fell, so the
//! finding violates it — neither that record nor any other sets it aside, and no later step of the
//! memory does (realm @nick/craft, nodes #874, #230).

use serde_json::Value;

use super::PriorDecision;
use super::judge::mark_contradicting;

/// The id of the record `f` was raised against; `None` when it names none.
pub(super) fn record_of(f: &Value) -> Option<&str> {
    f.get("againstRecord")?
        .get("record")?
        .as_str()
        .map(str::trim)
        .filter(|id| !id.is_empty())
}

/// `judged` split: those the records may answer, and those a lens raised against one.
pub(super) fn split(judged: Vec<Value>) -> (Vec<Value>, Vec<Value>) {
    judged.into_iter().partition(|f| record_of(f).is_none())
}

/// Each of `raised` marked as going against the record of `records` it names, with the lens's
/// why; one naming no record in hand is left as it is, still never set aside.
pub(super) fn marked(raised: Vec<Value>, records: &[PriorDecision]) -> Vec<Value> {
    raised
        .into_iter()
        .map(|f| {
            let id = record_of(&f).unwrap_or_default().to_owned();
            let d = records
                .iter()
                .find(|d| d.id == id || d.stores.contains(&id));
            let why = crate::js::text(f.get("againstRecord").and_then(|a| a.get("why")));
            let why = format!("raised by its lens against this record: {why}");
            mark_contradicting(f, d.map(|d| (d, why.as_str())))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{marked, record_of, split};
    use crate::memory::PriorDecision;

    #[test]
    fn a_finding_naming_a_record_is_split_off_and_marked_against_it() {
        let raised = json!({"title": "t", "againstRecord": {"record": " decision-1 ", "why": "the guard is gone at a.rs:3"}});
        let blank = json!({"title": "u", "againstRecord": {"record": "  ", "why": ""}});
        let (open, against) = split(vec![raised.clone(), blank.clone(), json!({"title": "v"})]);
        assert_eq!(open.len(), 2);
        assert_eq!(record_of(&blank), None);
        let d = PriorDecision {
            id: "decision-1".into(),
            ..PriorDecision::default()
        };
        let m = marked(against, &[d]);
        assert_eq!(m[0]["memoryContradicts"]["id"], json!("decision-1"));
        let why = m[0]["memoryContradicts"]["why"].as_str().unwrap();
        assert!(why.contains("the guard is gone at a.rs:3"), "{why}");
        let unknown = marked(vec![raised], &[]);
        assert!(unknown[0].get("memoryContradicts").is_none());
    }
}
