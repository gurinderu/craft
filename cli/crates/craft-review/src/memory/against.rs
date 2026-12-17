//! A finding a lens raised against a record (`againstRecord`): the record's ground fell, so the
//! finding violates it — neither that record nor any other sets it aside, and no later step of the
//! memory does (realm @nick/craft, nodes #874, #230). A prior that carries the mark from the round
//! that raised it is spared only by the record it names: any other record — a newer decision, one
//! that supersedes it — judges it as it judges any prior (realm @nick/craft, node #1038).

use serde_json::Value;

use super::PriorDecision;
use super::judge::mark_contradicting;

/// The id of the record `f` was raised against; `None` when it names none.
pub(crate) fn record_of(f: &Value) -> Option<&str> {
    f.get("againstRecord")?
        .get("record")?
        .as_str()
        .map(str::trim)
        .filter(|id| !id.is_empty())
}

/// Whether `f` was raised against `d`, by any id `d` is known by.
pub(super) fn names(f: &Value, d: &PriorDecision) -> bool {
    record_of(f).is_some_and(|id| id == d.id || d.stores.iter().any(|s| s == id))
}

/// `judged` split: those the records may answer, and those a lens raised against one this round —
/// a `carried` prior's mark spares it from the record it names alone ([`names`]), so it stays
/// with those the records answer.
pub(super) fn split(
    judged: Vec<Value>,
    carried: &dyn Fn(&Value) -> bool,
) -> (Vec<Value>, Vec<Value>) {
    judged
        .into_iter()
        .partition(|f| record_of(f).is_none() || carried(f))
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

/// Each of `kept` that names a record in hand marked as going against that record, in place of
/// any other mark a judge gave it; the rest as they are.
pub(super) fn own_marked(kept: Vec<Value>, records: &[PriorDecision]) -> Vec<Value> {
    let unmarked = kept
        .into_iter()
        .map(|mut f| {
            if records.iter().any(|d| names(&f, d))
                && let Some(o) = f.as_object_mut()
            {
                o.remove("memoryContradicts");
            }
            f
        })
        .collect();
    marked(unmarked, records)
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::{marked, names, own_marked, record_of, split};
    use crate::memory::PriorDecision;

    #[test]
    fn a_finding_naming_a_record_is_split_off_and_marked_against_it() {
        let raised = json!({"title": "t", "againstRecord": {"record": " decision-1 ", "why": "the guard is gone at a.rs:3"}});
        let blank = json!({"title": "u", "againstRecord": {"record": "  ", "why": ""}});
        let (open, against) = split(
            vec![raised.clone(), blank.clone(), json!({"title": "v"})],
            &|_| false,
        );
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

    #[test]
    fn a_carried_mark_stays_with_what_the_records_judge_and_names_its_record_by_any_id() {
        let carried =
            json!({"title": "t", "priorIndex": 0, "againstRecord": {"record": "store-9"}});
        let (open, against) = split(vec![carried.clone()], &|f| f.get("priorIndex").is_some());
        assert_eq!((open.len(), against.len()), (1, 0));
        let d = PriorDecision {
            id: "decision-1".into(),
            stores: vec!["store-9".into()],
            ..PriorDecision::default()
        };
        assert!(names(&carried, &d));
        let other = PriorDecision {
            id: "decision-2".into(),
            ..PriorDecision::default()
        };
        assert!(!names(&carried, &other) && !names(&json!({"title": "v"}), &d));
    }

    #[test]
    fn a_kept_finding_goes_against_the_record_it_names_over_a_judges_other_mark() {
        let judged = |record: Option<&str>| {
            let mut f = json!({"title": "t", "memoryContradicts": {"id": "decision-2", "kind": "decision", "why": "w"}});
            if let Some(id) = record {
                f["againstRecord"] = json!({"record": id, "why": "the guard is gone"});
            }
            f
        };
        let records = [
            PriorDecision {
                id: "decision-1".into(),
                ..PriorDecision::default()
            },
            PriorDecision {
                id: "decision-2".into(),
                ..PriorDecision::default()
            },
        ];
        let out = own_marked(
            vec![
                judged(Some("decision-1")),
                judged(Some("decision-9")),
                judged(None),
            ],
            &records,
        );
        let ids: Vec<&Value> = out.iter().map(|f| &f["memoryContradicts"]["id"]).collect();
        assert_eq!(
            ids,
            [
                &json!("decision-1"),
                &json!("decision-2"),
                &json!("decision-2")
            ]
        );
    }
}
