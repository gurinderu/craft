//! The report section of what the project rules covered (`projectRuleSection` in
//! `project-rule-apply.mjs`, the JavaScript the binary replaced).

use serde_json::Value;

use crate::plain::plain;

use super::super::judge::{WHY_MAX, clip};

/// One covered finding as its section lists it.
fn line(f: &Value) -> String {
    // `f.line || 0`: a missing, null, zero or empty line reads 0.
    let at = match f.get("line") {
        Some(Value::Number(n)) if n.as_i64() != Some(0) => n.to_string(),
        Some(Value::String(s)) if !s.is_empty() => s.clone(),
        Some(Value::Bool(true)) => "true".to_owned(),
        _ => "0".to_owned(),
    };
    // What a lens and a record wrote, plain: no escape reaches the report or the answer.
    let text = |k: &str| plain(&crate::js::text(f.get(k)));
    let (file, severity) = (text("file"), text("severity"));
    format!(
        "- {} · `{}:{at}` · {} · rule {} \"{}\" · {}",
        if f.get("severity").is_some_and(|v| !v.is_null()) {
            severity.as_str()
        } else {
            "?"
        },
        if file.is_empty() { "?" } else { &file },
        text("title"),
        f.get("priorDecision")
            .map_or_else(|| "?".to_owned(), |v| plain(&crate::js::text(Some(v)))),
        clip(&text("ruleTitle"), WHY_MAX),
        text("priorMatch"),
    )
}

/// The section listing the findings a rule covered and the `notices`; '' when there is neither.
#[must_use]
pub(in crate::memory) fn section(set_aside: &[Value], notices: &[String]) -> String {
    let own: Vec<String> = set_aside
        .iter()
        .filter(|f| f.get("priorKind").and_then(Value::as_str) == Some("rule"))
        .map(line)
        .chain(notices.iter().map(|n| format!("- ⚠️ {}", plain(n))))
        .collect();
    if own.is_empty() {
        return String::new();
    }
    format!(
        "\n\n## Covered by project rules (not in the verdict)\n{}",
        own.join("\n")
    )
}
