//! A record whose reason is over the 1200 chars it was once refused past is applied, its reason
//! kept whole and shown cut where it marks a finding (realm @nick/craft, node #987).

use serde_json::{Value, json};

use super::{REASON_CUT, set_aside, shown_reason};
use crate::memory::record::{parse, plain_label, read};

/// A reason of `n` UTF-16 units: letters and, last, one emoji of two units.
fn reason_of(n: usize) -> String {
    format!("{}😀", "a".repeat(n - 2))
}

fn record(kind: &str, body: &str) -> Value {
    json!({"kind": kind, "title": "unwrap may panic", "scope": "src/a.rs", "body": body,
        "status": "active", "line": 10, "lens": "correctness"})
}

#[test]
fn a_record_of_a_1605_char_reason_is_applied_with_its_whole_reason() {
    let body = reason_of(1605);
    let p = parse(
        Some(&json!([
            record("decision", &body),
            record("question", &body)
        ])),
        &[],
        &plain_label,
    );
    assert!(p.refused.is_empty(), "{:?}", p.refused);
    assert_eq!(p.decisions.len(), 2);
    assert!(p.decisions.iter().all(|d| d.reason == body));
}

#[test]
fn a_reason_within_1200_is_shown_whole_and_a_longer_one_cut_within_it_the_cut_said() {
    let at = reason_of(1200);
    assert_eq!(shown_reason(&at), at);
    for n in [1201, 1605] {
        let over = reason_of(n);
        let shown = shown_reason(&over);
        assert_eq!(crate::js::len(&shown), 1200, "{n}");
        let head = shown.strip_suffix(REASON_CUT).expect("the cut is said");
        assert!(over.starts_with(head), "{n}");
    }
    // A pair of UTF-16 units is never split: the emoji past the room is left out whole.
    let room = 1200 - crate::js::len(REASON_CUT);
    let paired = format!("{}😀{}", "a".repeat(room - 1), "b".repeat(400));
    let shown = shown_reason(&paired);
    assert_eq!(shown, format!("{}{REASON_CUT}", "a".repeat(room - 1)));
}

#[test]
fn multibyte_utf8_in_the_kept_prefix_is_counted_in_utf16_units() {
    let room = 1200 - crate::js::len(REASON_CUT);
    // é (2 UTF-8 bytes, 1 UTF-16 unit), 中 (3 UTF-8 bytes, 1 UTF-16 unit), 😀 (4 UTF-8 bytes, 2 UTF-16 units).
    let prefix = format!("é中😀{}", "a".repeat(room - 4));
    assert_eq!(crate::js::len(&prefix), room);
    let over = format!("{prefix}{}", "b".repeat(400));
    let shown = shown_reason(&over);
    assert_eq!(crate::js::len(&shown), 1200);
    assert_eq!(shown, format!("{prefix}{REASON_CUT}"));
}

#[test]
fn a_finding_a_long_reason_sets_aside_carries_it_cut_in_its_mark_and_its_deferral() {
    let body = reason_of(1605);
    let shown = shown_reason(&body).into_owned();
    let f = json!({"file": "src/a.rs", "line": 10, "why": "w"});
    for kind in ["decision", "question"] {
        let d = read(&record(kind, &body), "d").unwrap();
        let aside = set_aside(&f, &d, "title", "why");
        let why = aside["why"].as_str().unwrap();
        assert!(why.contains(&format!(": {shown} — ")), "{kind}: {why}");
        assert!(!why.contains(&body), "{kind}");
        if kind == "question" {
            assert_eq!(aside["deferral"]["reason"], json!(shown));
        }
    }
}

#[test]
fn every_other_fields_ceiling_still_refuses() {
    for (k, max) in [("scope", 300), ("author", 120), ("date", 40), ("link", 500)] {
        let mut o = record("decision", "ok here");
        o[k] = json!("x".repeat(max + 1));
        let why = read(&o, "d").unwrap_err();
        let name = match k {
            "author" => "who",
            "date" => "when",
            k => k,
        };
        assert!(
            why.contains(&format!(
                "{name} is {} chars, over the {max}-char ceiling",
                max + 1
            )),
            "{k}: {why}"
        );
    }
}
