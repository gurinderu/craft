//! What a lens, a record and a judge wrote reaches the memory part of the report and the answer
//! plain: each section's every text field, an escape in it never passed on (realm @nick/craft, node
//! #858).

use serde_json::json;

use super::apply::{refused_section, section};
use super::judge::contradiction_section;
use super::rules;

/// `t` dressed in an escape of each kind: a clipboard write, a screen clear, a title.
fn esc(t: &str) -> String {
    format!("\u{1b}]52;c;cHduZWQ=\u{7}{t}\u{1b}[2J\u{1b}]0;x\u{7}")
}

fn plain(out: &str) {
    assert!(!out.contains('\u{1b}') && !out.contains('\u{7}'), "{out:?}");
}

#[test]
fn a_set_aside_finding_is_listed_plain() {
    let f = json!({"priorKind": "decision", "severity": esc("Low"), "line": 2, "file": esc("a.rs"),
        "title": esc("a bug"), "why": esc("decided"), "priorMatch": esc("by title")});
    let out = section(&[f]);
    assert!(
        out.contains("- Low · `a.rs:2` · a bug · decided · by title"),
        "{out}"
    );
    plain(&out);
    let refused = refused_section(&[esc("record r1 has no commit")]);
    assert!(
        refused.contains("- ⚠️ record r1 has no commit"),
        "{refused}"
    );
    plain(&refused);
}

#[test]
fn a_covered_finding_and_a_rule_notice_are_listed_plain() {
    let f = json!({"priorKind": "rule", "severity": esc("Low"), "line": 2, "file": esc("a.rs"),
        "title": esc("a bug"), "priorDecision": esc("rule-1"), "ruleTitle": esc("no rollback"),
        "priorMatch": esc("judged")});
    let out = rules::section(&[f], &[esc("a rule was cut")]);
    assert!(
        out.contains("- Low · `a.rs:2` · a bug · rule rule-1 \"no rollback\" · judged"),
        "{out}"
    );
    assert!(out.contains("- ⚠️ a rule was cut"), "{out}");
    plain(&out);
}

#[test]
fn a_finding_against_a_record_is_listed_plain() {
    let f = json!({"severity": esc("High"), "line": 2, "file": esc("a.rs"), "title": esc("a bug"),
        "tier": "suspected",
        "memoryContradicts": {"id": esc("decision-1"), "kind": esc("decision"), "why": esc("it does")}});
    let out = contradiction_section(&[f]);
    assert!(
        out.contains(
            "- High · `a.rs:2` · a bug · goes against decision decision-1: it does · not confirmed (suspected)"
        ),
        "{out}"
    );
    plain(&out);
}
