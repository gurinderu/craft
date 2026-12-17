//! A row keeps every field of the finding it was filed from, so a round reopening it reads the
//! finding it was; a row written before it reads as it did.

use serde_json::{Value, json};

use super::{LedgerRow, repeats, returns_as};

/// A row as 0.67.0 filed it: its own fields alone, every optional one set.
const FILED_BY_0_67_0: &str = r#"{"file":"src/a.rs","line":3,"symbol":"f","severity":"High",
    "tier":"skipped","disposition":"rejected","source":"errors","ruleId":"R1","title":"f returns 1",
    "why":"w · note","toolRule":"clippy::x","sources":["errors"],"deferral":{"id":"q-1","reason":"r",
    "who":"w","when":"2026-05-01","link":"l","commit":"","scope":"src"},"coveredBy":"rule-1",
    "ruleBasis":"ab","verifySkipped":"why","setAsideNote":" · note"}"#;

fn harmed() -> Value {
    json!({"file": "src/a.rs", "line": 3, "ruleId": "R1", "title": "f drops a record",
           "severity": "High", "tier": "confirmed", "source": "errors", "why": "w",
           "harmLevel": "data-loss", "harmClaims": [{"harmLevel": "security", "claim": "c"}],
           "testGap": {"missing": true, "regression": "r"}, "missingTestMerged": true,
           "whereChecked": "src/a.rs:3", "repoRule": {"file": "AGENTS.md", "text": "t"},
           "profile": "nix", "againstRecord": {"record": "decision-1", "why": "w"}})
}

/// The row filed from `f`, written and read back as the next round reads it.
fn filed(f: &Value) -> LedgerRow {
    let text = serde_json::to_string(&LedgerRow::open(f)).unwrap();
    serde_json::from_str(&text).unwrap()
}

#[test]
fn a_reopened_finding_keeps_its_harm_its_test_gap_and_every_other_field() {
    let f = harmed();
    let back = filed(&f).finding();
    for k in [
        "harmLevel",
        "harmClaims",
        "testGap",
        "missingTestMerged",
        "whereChecked",
        "repoRule",
        "profile",
        "againstRecord",
    ] {
        assert!(f.get(k).is_some(), "{k}");
        assert_eq!(back.get(k), f.get(k), "{k}: {back}");
    }
}

#[test]
fn a_row_filed_by_0_67_0_reads_and_reopens_as_it_did() {
    let row: LedgerRow = serde_json::from_str(FILED_BY_0_67_0).unwrap();
    assert!(row.kept.is_empty(), "{:?}", row.kept);
    let old: Value = serde_json::from_str(FILED_BY_0_67_0).unwrap();
    assert_eq!(
        serde_json::to_value(&row).unwrap(),
        old,
        "it is filed again as it was"
    );
    let mut want = old;
    want.as_object_mut().unwrap().remove("disposition");
    assert_eq!(row.finding(), want);
}

#[test]
fn a_reader_of_its_own_fields_reads_a_row_with_kept_fields_as_before() {
    let row = filed(&harmed());
    let mut written = serde_json::to_value(&row).unwrap();
    let plain = serde_json::to_value(LedgerRow {
        kept: serde_json::Map::new(),
        ..row.clone()
    })
    .unwrap();
    let obj = written.as_object_mut().unwrap();
    for k in row.kept.keys() {
        assert!(
            obj.remove(k).is_some(),
            "{k} is filed beside the row's own fields"
        );
    }
    assert_eq!(written, plain);
}

/// The marks of the run that raised and judged a finding, other than its pool's stamps.
const RUN_MARKS: [&str; 13] = [
    "verifierReason",
    "votesDiscarded",
    "harmVerified",
    "priorTier",
    "priorDecision",
    "priorKind",
    "priorMatch",
    "ruleTitle",
    "lensAside",
    "priorIndex",
    "memoryContradicts",
    "ledgerDupOfUnverifiedPrior",
    "lens",
];

/// `f` as its run's pool stamps it, a lens round's finding merged with another's.
fn pooled(f: &Value) -> Value {
    let first = crate::dedup::stamped(f.clone(), crate::dedup::LENS, Some(2));
    let mut other = crate::dedup::stamped(f.clone(), crate::dedup::LENS, Some(1));
    other["foundInRound"] = json!(1);
    crate::dedup::with_rounds(first.clone(), &[&first, &other])
}

#[test]
fn where_its_run_found_it_is_not_kept() {
    let f = harmed();
    let stamped = pooled(&f);
    let stamps: Vec<&String> = stamped
        .as_object()
        .unwrap()
        .keys()
        .filter(|k| f.get(k.as_str()).is_none())
        .collect();
    assert!(stamps.len() >= 4, "{stamps:?}");
    let row = filed(&stamped);
    let back = row.finding();
    for k in stamps {
        assert!(!row.kept.contains_key(k) && back.get(k).is_none(), "{k}");
    }
    assert_eq!(back["harmLevel"], json!("data-loss"));
}

#[test]
fn what_its_run_said_of_it_is_not_kept() {
    let mut f = harmed();
    for k in RUN_MARKS {
        f.as_object_mut().unwrap().insert(k.into(), json!("x"));
    }
    let row = filed(&f);
    let back = row.finding();
    for k in RUN_MARKS {
        assert!(!row.kept.contains_key(k) && back.get(k).is_none(), "{k}");
    }
    assert_eq!(back["harmLevel"], json!("data-loss"));
}

#[test]
fn a_run_mark_a_row_was_filed_with_is_not_read_back() {
    let mut row = filed(&harmed());
    for k in RUN_MARKS {
        row.kept.insert(k.into(), json!("x"));
    }
    let text = serde_json::to_string(&row).unwrap();
    let back: LedgerRow = serde_json::from_str(&text).unwrap();
    let f = back.finding();
    for k in RUN_MARKS {
        assert!(f.get(k).is_none(), "{k}: {f}");
    }
    assert_eq!(f["testGap"], json!({"missing": true, "regression": "r"}));
}

#[test]
fn a_kept_field_never_stands_for_the_rows_own() {
    let mut row = filed(&harmed());
    for (k, v) in [
        ("file", json!("src/b.rs")),
        ("toolRule", json!("clippy::y")),
    ] {
        row.kept.insert(k.into(), v);
    }
    let back = row.finding();
    assert_eq!(back["file"], json!("src/a.rs"));
    assert!(back.get("toolRule").is_none(), "{back}");
}

#[test]
fn rows_match_as_they_did_whatever_they_keep() {
    let f = harmed();
    let bare = json!({"file": "src/a.rs", "line": 3, "ruleId": "R1", "title": "f drops a record",
                      "severity": "High", "source": "errors", "why": "w"});
    let (kept, plain) = (filed(&f), filed(&bare));
    assert!(!kept.kept.is_empty() && plain.kept.is_empty());
    let tool = json!({"file": "src/a.rs", "line": 3, "ruleId": "R1", "title": "f drops a record",
                      "source": "clippy", "toolRule": "clippy::z", "lens": "deadnix"});
    let other = json!({"file": "src/a.rs", "line": 9, "ruleId": "R1", "title": "f drops a record"});
    for g in [&f, &bare, &tool, &other] {
        for located in [true, false] {
            assert_eq!(
                repeats(g, &kept.finding(), located),
                repeats(g, &plain.finding(), located),
                "{g}"
            );
        }
        assert_eq!(returns_as(g, &kept), returns_as(g, &plain), "{g}");
    }
    let lensed =
        filed(&json!({"file": "src/a.rs", "ruleId": "R1", "source": "errors", "lens": "deadnix"}));
    assert!(lensed.finding().get("lens").is_none());
}

#[test]
fn a_kept_key_the_row_writes_itself_is_never_written_twice() {
    let mut row = filed(&harmed());
    for (k, v) in [
        ("file", json!("src/b.rs")),
        ("toolRule", json!("clippy::y")),
        ("disposition", json!("rejected")),
    ] {
        row.kept.insert(k.into(), v);
    }
    let text = serde_json::to_string(&row).unwrap();
    assert_eq!(text.matches("\"file\":\"src/").count(), 1, "{text}");
    assert!(!text.contains("src/b.rs"), "{text}");
    assert!(
        !text.contains("toolRule") && !text.contains("rejected"),
        "{text}"
    );
    let back: crate::chain::RoundRecord = serde_json::from_str(&format!(
        r#"{{"version":1,"repo":"r","branch":"b","head":"h","round":2,"finishedAtMs":1,"ledger":[{text}]}}"#
    ))
    .unwrap();
    let back = &back.ledger[0];
    assert_eq!(
        (
            back.file.as_str(),
            back.tool_rule.as_str(),
            back.disposition.as_str()
        ),
        ("src/a.rs", "", "open")
    );
    assert_eq!(back.kept, filed(&harmed()).kept);
}
