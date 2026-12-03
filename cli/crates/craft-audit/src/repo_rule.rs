//! A broken form rule of the repository in an audit (realm @nick/craft, node #876). The review
//! holds a broken repository rule must-fix, as the change under review brought it; an audit reads
//! code as it stands, all of it old, so there a rule of the code's form — file or function size,
//! layout, naming, style, marked `repoRule.form` — allows at most Medium and alone never gives
//! Block. Any other written rule is judged as the review judges it, and so is a rule that does not
//! say it is one of form — every rule an older binary settled, which never wrote `form`. Settling
//! caps the finding ([`cap`]), before the decision memory keeps it, so the report reads it capped
//! from either list; the verdict counts it no higher ([`counted`]) whichever it reads.

use serde_json::{Map, Value};

/// The most a finding resting on a broken form rule alone is in an audit.
pub const CEILING: &str = "Medium";

/// The harm level of a broken repository rule.
const LEVEL: &str = "repo-rule";

fn severity(f: &Value) -> &str {
    f.get("severity").and_then(Value::as_str).unwrap_or("")
}

/// Whether `f` rests on a broken form rule above [`CEILING`]: its harm level, as settling left it —
/// the one its verifier confirmed, or its own —, is `repo-rule`, and the rule it cites is marked a
/// form rule (`repoRule.form`; absent, it is not one).
fn over(f: &Value) -> bool {
    let form = f
        .get("repoRule")
        .and_then(|r| r.get("form"))
        .and_then(Value::as_bool)
        == Some(true);
    form && f.get("harmLevel").and_then(Value::as_str) == Some(LEVEL)
        && matches!(severity(f), "Critical" | "High")
}

/// `f` lowered to [`CEILING`] when it rests on a broken form rule above it, saying so;
/// unchanged otherwise.
#[must_use]
pub fn cap(f: &Value) -> Value {
    if !over(f) {
        return f.clone();
    }
    let mut o: Map<String, Value> = f.as_object().cloned().unwrap_or_default();
    let why = format!(
        "{} (lowered to {CEILING} from {}: an audit reads code as it stands, none of it brought by a change, so a broken form rule of the repository there is at most {CEILING} and alone never blocks)",
        f.get("why").and_then(Value::as_str).unwrap_or(""),
        severity(f),
    );
    o.insert("severity".into(), Value::String(CEILING.into()));
    o.insert("why".into(), Value::String(why));
    Value::Object(o)
}

/// The severity the verdict counts `f` at: [`CEILING`] for one resting on a broken form rule above
/// it, its own otherwise.
#[must_use]
pub fn counted(f: &Value) -> &str {
    if over(f) { CEILING } else { severity(f) }
}

#[cfg(test)]
mod tests;
