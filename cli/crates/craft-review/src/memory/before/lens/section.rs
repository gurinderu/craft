//! The report's sections of what the lenses set aside (realm @nick/craft, node #874): each finding
//! a lens set aside on a checked ground, with its record, where the ground was checked and the
//! evidence of its intent; and the questions for the owner its records left.

use serde_json::Value;

use super::LENS_ASIDE;
use crate::js;

/// A field of what a lens or a record wrote, plain ([`crate::plain::line`], realm @nick/craft,
/// node #858): no escape sequence or line break of it reaches the report.
fn text(v: Option<&Value>) -> String {
    crate::plain::line(&js::text(v))
}

/// Whether `f` was set aside by a lens.
pub(in crate::memory) fn is_lens_aside(f: &Value) -> bool {
    f.get(LENS_ASIDE).is_some()
}

/// One finding a lens set aside, as its section lists it.
fn line(f: &Value) -> String {
    let aside = f.get(LENS_ASIDE).cloned().unwrap_or_default();
    let claim = text(aside.get("intent").and_then(|i| i.get("claim")));
    let intent = if claim.trim().is_empty() {
        "no intent claimed".to_owned()
    } else {
        let against = text(aside.get("intent").and_then(|i| i.get("checkedAgainst")));
        format!("intent: {claim} — checked against: {against}")
    };
    let record = text(f.get("priorDecision"));
    format!(
        "- {} · `{}:{}` · {} · record {record} · by the {} lens · ground checked at {} · {intent}",
        text(f.get("severity")),
        text(f.get("file")),
        f.get("line").and_then(Value::as_i64).unwrap_or(0),
        text(f.get("title")),
        text(aside.get("lens")),
        text(aside.get("groundCheckedAt")),
    )
}

/// The section of the findings of `set_aside` a lens set aside; '' when none was.
pub(in crate::memory) fn section(set_aside: &[Value]) -> String {
    let lines: Vec<String> = set_aside
        .iter()
        .filter(|f| is_lens_aside(f))
        .map(line)
        .collect();
    if lines.is_empty() {
        return String::new();
    }
    format!(
        "\n\n## Set aside by a lens on a checked ground (not in the verdict)\n{}",
        lines.join("\n")
    )
}

/// The questions for the owner; '' when there is none.
pub(in crate::memory) fn owner_section(questions: &[String]) -> String {
    if questions.is_empty() {
        return String::new();
    }
    let lines: Vec<String> = questions
        .iter()
        .map(|q| format!("- {}", crate::plain::line(q)))
        .collect();
    format!("\n\n## Questions for the owner\n{}", lines.join("\n"))
}
