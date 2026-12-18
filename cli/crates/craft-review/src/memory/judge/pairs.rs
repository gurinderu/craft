//! The pairs a judge reads, as `judgePair` and `rulePair` build them and `JSON.stringify` writes
//! them: each field in the engine's order, so the prompt is the engine's to the byte.

use serde_json::Value;

use super::super::PriorDecision;
use super::{TITLE_MAX, WHY_MAX, body_of, clip, clip_field, lenses_text};

/// A JSON string, escaped as `JSON.stringify` escapes it.
fn s(text: &str) -> String {
    Value::String(text.to_owned()).to_string()
}

/// An object of `fields`, each already written, in the order given.
fn object(fields: &[(&str, String)]) -> String {
    let inner: Vec<String> = fields
        .iter()
        .map(|(k, v)| format!("{}:{v}", s(k)))
        .collect();
    format!("{{{}}}", inner.join(","))
}

/// The finding's side of a match pair.
fn match_finding(f: &Value) -> String {
    object(&[
        ("title", s(&clip_field(f, "title"))),
        ("file", s(&clip_field(f, "file"))),
        ("line", crate::js::finding_line(f.get("line")).to_string()),
        ("lens", s(&clip(&lenses_text(f), WHY_MAX))),
        ("toolRule", s(&clip_field(f, "toolRule"))),
        ("body", s(&body_of(f))),
    ])
}

/// One record–finding pair of the match judge, numbered `i` (`judgePair`): the record's reason left
/// out, every field quoted data.
fn match_pair(i: usize, d: &PriorDecision, f: &Value) -> String {
    let record = object(&[
        ("kind", s(d.kind.name())),
        ("id", s(&d.id)),
        ("title", s(&clip(&d.title, TITLE_MAX))),
        ("file", s(&d.scope)),
        ("line", d.line.to_string()),
        ("lens", s(&clip(&d.lens, WHY_MAX))),
        ("toolRule", s(&clip(&d.tool_rule, WHY_MAX))),
    ]);
    object(&[
        ("pair", i.to_string()),
        ("record", record),
        ("finding", match_finding(f)),
    ])
}

/// The rule's fields as the rule judge reads them, without its table index.
fn rule_fields(r: &PriorDecision) -> [(&'static str, String); 4] {
    [
        ("id", s(&r.id)),
        ("rule", s(&clip(&r.title, TITLE_MAX))),
        ("scope", s(&r.scope)),
        ("lens", s(&clip(&r.lens, WHY_MAX))),
    ]
}

/// The finding's fields as the rule judge reads them, without its table index.
fn rule_finding_fields(f: &Value) -> [(&'static str, String); 6] {
    [
        ("severity", s(&clip_field(f, "severity"))),
        ("title", s(&clip_field(f, "title"))),
        ("file", s(&clip_field(f, "file"))),
        ("line", crate::js::finding_line(f.get("line")).to_string()),
        ("lens", s(&clip(&lenses_text(f), WHY_MAX))),
        ("body", s(&body_of(f))),
    ]
}

/// Inserts a serialized record into `seen`/`items` once and returns its table index.
fn intern(seen: &mut Vec<String>, items: &mut Vec<String>, fields: &[(&str, String)]) -> usize {
    let key = object(fields);
    if let Some(idx) = seen.iter().position(|k| *k == key) {
        return idx;
    }
    let idx = seen.len();
    seen.push(key);
    let mut with_index = Vec::with_capacity(fields.len() + 1);
    with_index.push(("index", idx.to_string()));
    with_index.extend(fields.iter().map(|(k, v)| (*k, v.clone())));
    items.push(object(&with_index));
    idx
}

/// The match judge's pairs as one JSON list.
pub(in crate::memory) fn match_pairs_json(pairs: &[(&PriorDecision, &Value)]) -> String {
    let items: Vec<String> = pairs
        .iter()
        .enumerate()
        .map(|(i, (d, f))| match_pair(i, d, f))
        .collect();
    format!("[{}]", items.join(","))
}

/// The rule judge's pairs as one JSON object with deduplicated `rules` and `findings` tables so
/// shared rules and findings are sent once rather than repeated per pair.
pub(in crate::memory) fn rule_pairs_json(pairs: &[(&PriorDecision, &Value)]) -> String {
    let (mut rule_keys, mut rules) = (Vec::new(), Vec::new());
    let (mut finding_keys, mut findings) = (Vec::new(), Vec::new());
    let mut links = Vec::with_capacity(pairs.len());
    for (i, (r, f)) in pairs.iter().enumerate() {
        let ri = intern(&mut rule_keys, &mut rules, &rule_fields(r));
        let fi = intern(&mut finding_keys, &mut findings, &rule_finding_fields(f));
        links.push(object(&[
            ("pair", i.to_string()),
            ("rule", ri.to_string()),
            ("finding", fi.to_string()),
        ]));
    }
    object(&[
        ("rules", format!("[{}]", rules.join(","))),
        ("findings", format!("[{}]", findings.join(","))),
        ("pairs", format!("[{}]", links.join(","))),
    ])
}
