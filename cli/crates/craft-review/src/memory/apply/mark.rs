//! What a finding a record answers carries (`priorDecisionMark`, `reraiseReason`, `reraisedNote` in
//! `prior-decision-apply.mjs`, the JavaScript the binary replaced): set aside, the record's mark; raised again, why.

use craft_store::js::JsStr;
use serde_json::{Map, Value, json};

use super::{PriorDecision, RecordKind, Scope, matching, or};
use crate::absorbed::{DEFERRAL_RELEASED, REOPENED, RULE_LET_GO, SUFFIXES};

/// What [`noted`] puts between a finding's rationale and the note it appends.
const SEP: &str = " · ";
/// The openings of the notes a record setting a finding aside appends to its rationale: a decision's,
/// a deferred question's and a project rule's.
const REJECTED: &str = "REJECTED BEFORE: ";
const DEFERRED: &str = "KNOWN AND DEFERRED: ";
pub(in crate::memory) const COVERED: &str = "COVERED BY PROJECT RULE: ";

/// What every record's note ends with: its kind and id in parentheses.
const NOTE_CLOSES: [&str; 3] = ["decision ", "question ", "rule "];

/// `why` without the notes records setting its finding aside appended to it, from the first one
/// on, and with the marks later rounds put after them: the rationale a verifier may judge the
/// finding by afresh, and why it came back (realm @nick/craft, node #847).
pub(crate) fn without_notes(why: &str) -> String {
    let end = marks_at(why);
    let (body, tail) = (why.get(..end).unwrap_or(why), why.get(end..).unwrap_or(""));
    let cut = [REJECTED, DEFERRED, COVERED]
        .iter()
        .filter_map(|m| body.find(&format!("{SEP}{m}")))
        .min()
        .unwrap_or(body.len());
    format!("{}{tail}", body.get(..cut).unwrap_or(body))
}

/// Where the marks later rounds put at the end of `why` begin, each peeled off from the end while
/// its text does not end as a record's note does, so a note whose own text reads like a mark leaves
/// with the note.
fn marks_at(why: &str) -> usize {
    let mut end = why.len();
    while let Some(at) = why.get(..end).and_then(last_mark).filter(|at| *at < end) {
        end = at;
    }
    end
}

/// Where the last round's mark in `s` begins, when `s` ends with one: a mark's opening read from the
/// end, whose text runs to the end without closing a record's note.
fn last_mark(s: &str) -> Option<usize> {
    let at = SUFFIXES
        .iter()
        .chain(&[REOPENED, RULE_LET_GO, DEFERRAL_RELEASED])
        .filter_map(|m| s.rfind(m))
        .max()?;
    (!closes_note(s.get(at..)?)).then_some(at)
}

/// Whether `tail` ends as a record's note does, `(decision d)`, `(question q)` or `(rule r)`.
fn closes_note(tail: &str) -> bool {
    let Some(inner) = tail
        .strip_suffix(')')
        .and_then(|t| t.rfind(" (").and_then(|at| t.get(at + 2..)))
    else {
        return false;
    };
    NOTE_CLOSES.iter().any(|k| {
        inner
            .strip_prefix(k)
            .is_some_and(|id| !id.is_empty() && !id.contains([' ', '(', ')']))
    })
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
mod tests {
    use serde_json::json;

    use super::{PriorDecision, RecordKind, set_aside, without_notes};
    use crate::memory::Pull;

    #[test]
    fn a_rationale_sheds_every_records_note_and_keeps_its_own_text() {
        let q = PriorDecision {
            id: "question-1".into(),
            kind: RecordKind::Question,
            reason: "later".into(),
            ..PriorDecision::default()
        };
        let aside = set_aside(&json!({"why": "w · x"}), &q, "title", "why");
        assert!(
            aside["why"]
                .as_str()
                .unwrap()
                .contains("KNOWN AND DEFERRED")
        );
        assert_eq!(without_notes(aside["why"].as_str().unwrap()), "w · x");
        assert_eq!(
            without_notes("w · x — fix incomplete: y"),
            "w · x — fix incomplete: y"
        );
        assert_eq!(
            without_notes("REJECTED BEFORE: r (decision d)"),
            "REJECTED BEFORE: r (decision d)"
        );
    }

    const NOTE: &str = "REJECTED BEFORE: r — rev, 2026-05-01, no link (decision d)";
    const RULE_LET_GO: &str =
        " (its project rule's cover no longer holds: the finding is no longer in its rule's scope)";
    const RELEASED: &str = " (its deferral was released by a record that answers its question; not adjudicated this round, kept still open)";
    const REOPENED: &str = " (reopened: set aside, but the code around it changed)";

    #[test]
    fn a_rule_covers_note_leaves_too() {
        assert_eq!(
            without_notes("w · COVERED BY PROJECT RULE: t (rule r)"),
            "w"
        );
        assert_eq!(
            without_notes(&format!("w · COVERED BY PROJECT RULE: t (rule r) · {NOTE}")),
            "w"
        );
    }

    #[test]
    fn the_marks_a_later_round_put_after_the_notes_stay() {
        for mark in [
            RULE_LET_GO,
            RELEASED,
            REOPENED,
            " — fix incomplete: y",
            " — fix incomplete: y (decision to cache it)",
        ] {
            assert_eq!(
                without_notes(&format!("w · {NOTE}{mark}")),
                format!("w{mark}"),
                "{mark}"
            );
        }
        let marks = format!("{RULE_LET_GO}{REOPENED}");
        assert_eq!(
            without_notes(&format!("w · {NOTE}{marks}")),
            format!("w{marks}")
        );
        let marks = format!("{RELEASED} — fix incomplete: y");
        assert_eq!(
            without_notes(&format!("w · {NOTE}{marks}")),
            format!("w{marks}")
        );
    }

    #[test]
    fn a_notes_own_text_that_reads_like_a_round_mark_leaves_with_the_note() {
        for fake in [
            RULE_LET_GO,
            RELEASED,
            REOPENED,
            " — fix incomplete: y",
            " — REGRESSED after fix",
        ] {
            let rejected =
                format!("w · REJECTED BEFORE: r{fake} — rev, 2026-05-01, no link (decision d)");
            assert_eq!(without_notes(&rejected), "w", "{fake}");
            let covered = format!("w · COVERED BY PROJECT RULE: t{fake} (rule r)");
            assert_eq!(without_notes(&covered), "w", "{fake}");
            let deferred = format!(
                "w · KNOWN AND DEFERRED: later{fake} — rev, 2026-05-01, no link (question q){RULE_LET_GO}"
            );
            assert_eq!(
                without_notes(&deferred),
                format!("w{RULE_LET_GO}"),
                "{fake}"
            );
        }
    }

    #[test]
    fn a_questions_pull_requests_and_scope_ride_its_deferral_and_none_is_written_without_them() {
        let pr = Pull {
            repo: "owner/repo".into(),
            number: 7,
        };
        let mut q = PriorDecision {
            id: "question-abcdef0123".into(),
            kind: RecordKind::Question,
            link: "https://github.com/owner/repo/issues/3".into(),
            scope: "src/net".into(),
            pulls: vec![pr],
            ..PriorDecision::default()
        };
        let f = json!({"file": "a.rs", "why": "w"});
        let aside = set_aside(&f, &q, "title", "why");
        assert_eq!(
            aside["deferral"]["pulls"],
            json!([{"repo": "owner/repo", "number": 7}])
        );
        assert_eq!(aside["deferral"]["scope"], json!("src/net"));
        q.pulls.clear();
        q.scope.clear();
        let aside = set_aside(&f, &q, "title", "why");
        assert!(aside["deferral"].get("pulls").is_none(), "{aside}");
        assert!(aside["deferral"].get("scope").is_none(), "{aside}");
        assert_eq!(aside["deferral"]["link"], json!(q.link));
    }
}
