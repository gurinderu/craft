//! What a finding a record answers carries (`priorDecisionMark`, `reraiseReason`, `reraisedNote` in
//! `prior-decision-apply.mjs`, the JavaScript the binary replaced): set aside, the record's mark; raised again, why.

use craft_store::js::JsStr;
use serde_json::{Map, Value, json};

use super::{PriorDecision, RecordKind, Scope, matching, or};
use crate::absorbed::opens_mark;

/// What [`noted`] puts between a finding's rationale and the note it appends.
const SEP: &str = " · ";
/// The openings of the notes a record setting a finding aside appends to its rationale: a decision's,
/// a deferred question's and a project rule's.
const REJECTED: &str = "REJECTED BEFORE: ";
const DEFERRED: &str = "KNOWN AND DEFERRED: ";
pub(in crate::memory) const COVERED: &str = "COVERED BY PROJECT RULE: ";

/// Each note's opening with the kind its closing names, `(decision d)`, `(question q)`, `(rule r)`.
const NOTES: [(&str, &str); 3] = [
    (REJECTED, "decision"),
    (DEFERRED, "question"),
    (COVERED, "rule"),
];

/// `why` without the notes records setting its finding aside appended to it, and with the marks
/// later rounds put around them: the rationale a verifier may judge the finding by afresh, and why
/// it came back (realm @nick/craft, node #847).
pub(crate) fn without_notes(why: &str) -> String {
    let (mut out, mut rest) = (String::new(), why);
    while let Some((at, end)) = next_note(rest) {
        out.push_str(rest.get(..at).unwrap_or(""));
        rest = rest.get(end..).unwrap_or("");
    }
    out.push_str(rest);
    out
}

/// Where the first note in `s` begins and ends.
fn next_note(s: &str) -> Option<(usize, usize)> {
    let (at, kind) = NOTES
        .iter()
        .filter_map(|(open, kind)| s.find(&format!("{SEP}{open}")).map(|at| (at, *kind)))
        .min_by_key(|(at, _)| *at)?;
    Some((at, at + note_len(s.get(at..)?, kind)))
}

/// How far the note `s` opens with runs: to the first closing of its `kind` that is followed by
/// what follows a note in a row set aside unverified — the end, another note, a round's mark — so
/// neither a closing in its own text nor one a mark echoes ends it; with none, to its first
/// closing; with no closing, to the end.
fn note_len(s: &str, kind: &str) -> usize {
    let ends = closings(s, kind);
    ends.iter()
        .copied()
        .find(|end| follows_note(s.get(*end..).unwrap_or("")))
        .or_else(|| ends.first().copied())
        .unwrap_or(s.len())
}

/// Where each `({kind} <id>)` in `s` ends.
fn closings(s: &str, kind: &str) -> Vec<usize> {
    let open = format!(" ({kind} ");
    s.match_indices(open.as_str())
        .filter_map(|(at, _)| {
            let from = at + open.len();
            let id = s.get(from..)?.find(')')?;
            let ok = id > 0 && !s.get(from..from + id)?.contains([' ', '(']);
            ok.then_some(from + id + 1)
        })
        .collect()
}

/// Whether `tail` is what may follow a note: nothing, another note, or a round's mark.
fn follows_note(tail: &str) -> bool {
    tail.is_empty()
        || opens_mark(tail)
        || NOTES
            .iter()
            .any(|(open, _)| tail.strip_prefix(SEP).is_some_and(|t| t.starts_with(open)))
}

/// The mark a set-aside finding carries (`priorDecisionMark`, `deferralMark`).
fn mark(d: &PriorDecision) -> String {
    let (who, when) = (
        or(&d.who, "author not recorded"),
        or(&d.when, "date not recorded"),
    );
    let link = or(&d.link, "no link");
    if d.kind == RecordKind::Question {
        return format!(
            "{DEFERRED}{} — {who}, {when}, {link} (question {})",
            d.reason, d.id
        );
    }
    format!(
        "{REJECTED}{} — {who}, {when}, {link} ({} {})",
        d.reason,
        d.kind.label(),
        d.id
    )
}

/// Why `f`'s severity raises it again whatever `d` says (`severityReason`).
fn severity_reason(f: &Value, d: &PriorDecision) -> String {
    let critical = f
        .get("severity")
        .and_then(Value::as_str)
        .is_some_and(|s| s.js_trim().eq_ignore_ascii_case("critical"));
    if critical {
        let what = if d.kind == RecordKind::Question {
            "deferred question"
        } else {
            "decision"
        };
        return format!("a Critical finding is never set aside by a prior {what}");
    }
    if d.kind == RecordKind::Question {
        return "a High finding is never set aside by a prior deferred question".into();
    }
    if d.deferred {
        return "a High finding is never set aside by a recorded deferral".into();
    }
    "a High finding is set aside only by a human's decision (decidedBy: human), and this one is not"
        .into()
}

/// Why record `d` cannot set finding `f` aside; '' when it can (`reraiseReason`).
pub(in crate::memory) fn reraise_reason(f: &Value, d: &PriorDecision, scope: &Scope) -> String {
    if matching::reraised_by_rank(f, d) {
        return severity_reason(f, d);
    }
    let Some(anchor) = d.anchor() else {
        return format!(
            "the {} records no commit and no date, so an unchanged scope cannot be established",
            d.kind.label()
        );
    };
    if scope.missing.contains(&d.id) {
        return scope.missing_why(d, &anchor);
    }
    if !scope.unchanged.contains(&d.id) {
        return format!(
            "the code in {} changed {} (or that could not be checked)",
            d.scope,
            scope.changed(d, &anchor)
        );
    }
    String::new()
}

/// The note a finding raised again despite its record carries (`reraisedNote`).
pub(super) fn reraised_note(d: &PriorDecision, why: &str) -> String {
    let before = if d.kind == RecordKind::Question {
        "Deferred before"
    } else {
        "Rejected before"
    };
    format!(
        "{before} ({} {}, {}, {}) — raised again: {why}.",
        d.kind.label(),
        d.id,
        or(&d.who, "author not recorded"),
        or(&d.when, "date not recorded")
    )
}

/// `f` with `note` appended to its field `key` (the review's `why`), and `extra` fields set.
pub(in crate::memory) fn noted(f: &Value, key: &str, note: &str, extra: &[(&str, Value)]) -> Value {
    let mut o: Map<String, Value> = f.as_object().cloned().unwrap_or_default();
    let was = o.get(key).and_then(Value::as_str).unwrap_or("").to_owned();
    o.insert(key.into(), Value::from(format!("{was}{SEP}{note}")));
    for (k, v) in extra {
        o.insert((*k).to_owned(), v.clone());
    }
    Value::Object(o)
}

/// `f` set aside by `d`, matched as `how`, its mark appended to its field `key`.
pub(in crate::memory) fn set_aside(f: &Value, d: &PriorDecision, how: &str, key: &str) -> Value {
    let tier = f.get("tier").and_then(Value::as_str).unwrap_or("confirmed");
    let mut extra = vec![
        ("priorTier", Value::from(tier)),
        ("priorDecision", Value::from(d.id.as_str())),
        ("priorKind", json!(d.kind)),
        ("priorMatch", Value::from(how)),
    ];
    if d.kind == RecordKind::Question {
        let mut deferral = json!({"id": d.id, "reason": d.reason, "who": d.who, "when": d.when, "link": d.link, "commit": d.commit});
        // Its pull requests ride beside `link`, which names only one link, and not always a pull
        // request's: the next round anchors the deferral by them; and its scope, which the next
        // round checks unchanged, as this check did (realm @nick/craft, node #680).
        if let Some(o) = deferral.as_object_mut() {
            if !d.pulls.is_empty() {
                o.insert("pulls".into(), json!(d.pulls));
            }
            if !d.scope.is_empty() {
                o.insert("scope".into(), json!(d.scope));
            }
        }
        extra.push(("deferral", deferral));
    }
    noted(f, key, &mark(d), &extra)
}

#[cfg(test)]
mod tests;
