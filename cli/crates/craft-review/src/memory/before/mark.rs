//! What a finding set aside before verification carries, and what the run says of them (realm
//! @nick/craft, node #847).

use serde_json::Value;

/// The tier of a finding the memory set aside before any verifier judged it: neither `confirmed`,
/// which no verifier said, nor `unverified`, which the next round would carry with no one to judge
/// it. A `rejected` row of it is carry-checked there, a `covered` one adjudicated or its cover
/// reused, and either one reopened goes to the verifiers as a finding of that round, out of the
/// verdict until one confirms it (`rereview::reverify`).
pub(crate) const SKIPPED: &str = "skipped";

/// `aside`, finding `f` with its record's note appended to its rationale, marked as set aside
/// before verification, `why` naming the record and the reason. The note is kept as the exact
/// text appended, so the round that reopens it takes that out and nothing else (`setAsideNote`).
pub(super) fn skipped(f: &Value, aside: Value, why: &str) -> Value {
    let rationale = |v: &Value| {
        v.get("why")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned()
    };
    let (was, now) = (rationale(f), rationale(&aside));
    let note = now.strip_prefix(&was).unwrap_or("").to_owned();
    let mut aside = aside;
    if let Some(o) = aside.as_object_mut() {
        o.insert("priorTier".into(), Value::from(SKIPPED));
        o.insert("verifySkipped".into(), Value::from(why));
        if !note.is_empty() {
            o.insert("setAsideNote".into(), Value::from(note));
        }
    }
    aside
}

/// The run's notes on what was set aside before verification, `left` how many go on to it; none
/// when nothing was.
pub(super) fn notes(decided: usize, tooled: usize, reused: usize, left: usize) -> Vec<String> {
    let mut out = Vec::new();
    if decided > 0 {
        out.push(format!("prior decisions: {decided} finding(s) set aside before verification — a decision matched each outright, its scope unchanged, and no verified harm could raise it again; no verifier spent on them"));
    }
    if tooled > 0 {
        out.push(format!("project rules: {tooled} finding(s) covered before verification — a rule names each one's tool rule exactly; no verifier or rule judge spent on them"));
    }
    if reused > 0 {
        out.push(format!("project rules: {reused} re-reported finding(s) left out — each repeats at its site a prior finding its rule still covers (listed under that rule), the finding, its file, the rule and the lint configuration unchanged since that cover; no verifier or rule judge spent on them"));
    }
    let aside = decided + tooled + reused;
    if aside > 0 {
        out.push(format!(
            "memory before verification: {} candidate(s), {aside} set aside, {left} go on to verification",
            aside + left
        ));
    }
    out
}
