//! A finding whose whole content is that a test is weaker than it could be, at code its verifiers
//! judged correct, held at Low whatever floor or verified harm raised it, so it never holds the
//! verdict (realm @nick/craft, nodes #895, #986). The verifier says so in `testStrengthOnly`; a
//! finding naming wrong behaviour, a lost record, a security or data-loss path, or a promised
//! behaviour with no test at all is not this class, and its verifier answers false. A finding that
//! names a security or data-loss harm — its own or one of its merged claims — or that is a missing
//! test (`testGap` `missing`: no test pins the behaviour at all), itself or any finding merged into
//! it, is never held, whatever its votes say.

use craft_kernel::verdict::{HarmLevel, Severity, hold_test_strength, strict_majority};
use serde_json::{Map, Value};

use super::{note, text};

/// The verifier's answer: the finding is only a test weaker than it could be, the code correct.
const VOTE: &str = "testStrengthOnly";
/// The settled finding's mark that a strict majority of its verifiers answered so.
pub(crate) const MARK: &str = "testStrengthAtCorrectCode";
/// The test gap that is no test at all, never held.
const MISSING: &str = "missing";
/// A merged finding's mark that one of its members was a missing test, whatever its base's own
/// `testGap` says: the merge keeps the base's reading, and this keeps the guard.
const MISSING_MEMBER: &str = "missingTestMerged";

/// Whether `f` is a missing test, or a finding a missing test was merged into.
fn is_missing(f: &Value) -> bool {
    text(f, "testGap") == Some(MISSING) || f.get(MISSING_MEMBER) == Some(&Value::Bool(true))
}

/// Marks the merged finding `out` when one of its `members` was a missing test and its base is
/// not one itself.
pub(crate) fn carry_missing(out: &mut Map<String, Value>, members: &[&Value]) {
    if text_of(out, "testGap") != Some(MISSING) && members.iter().any(|m| is_missing(m)) {
        out.insert(MISSING_MEMBER.into(), Value::Bool(true));
    }
}

fn text_of<'a>(m: &'a Map<String, Value>, k: &str) -> Option<&'a str> {
    m.get(k).and_then(Value::as_str)
}

/// Whether a strict majority of the shaped `votes` judge the finding test strength at correct code.
pub(crate) fn judged(votes: &[&Value]) -> bool {
    let yes = votes
        .iter()
        .filter(|v| v.get(VOTE).and_then(Value::as_bool) == Some(true))
        .count();
    strict_majority(yes, votes.len())
}

/// `f` without the mark, which only its verifiers' votes may set: a lens never sets it.
pub(crate) fn unmarked(f: &Value) -> Value {
    let mut out: Map<String, Value> = f.as_object().cloned().unwrap_or_default();
    if out.remove(MARK).is_none() {
        return f.clone();
    }
    Value::Object(out)
}

/// `f` marked as test strength at correct code.
pub(crate) fn marked(f: &Value) -> Value {
    let mut out: Map<String, Value> = f.as_object().cloned().unwrap_or_default();
    out.insert(MARK.into(), Value::Bool(true));
    Value::Object(out)
}

/// Whether `f` names a security or data-loss harm: its own level (the verified one, once raised) or
/// a merged claim's.
fn names_kept_harm(f: &Value) -> bool {
    let claims = f.get("harmClaims").and_then(Value::as_array);
    let claimed = claims
        .into_iter()
        .flatten()
        .filter_map(|c| text(c, "harmLevel"));
    text(f, "harmLevel")
        .into_iter()
        .chain(claimed)
        .any(|l| HarmLevel::parse(l).is_some_and(HarmLevel::is_never_held))
}

/// Whether `f` is exempt from [`hold`] (either a missing test or naming a security/data-loss harm).
pub(crate) fn exempt_from_hold(f: &Value) -> bool {
    names_kept_harm(f) || is_missing(f)
}

/// `f` held at Low, with a note saying why, when it carries the mark, sits above Low, names no
/// security or data-loss harm and is not a missing test, nor merged from one; else unchanged.
pub(crate) fn hold(f: &Value) -> Value {
    let severity = text(f, "severity").unwrap_or("");
    let Some(raw) = Severity::parse(severity) else {
        return f.clone();
    };
    let marked = f.get(MARK) == Some(&Value::Bool(true));
    let held = hold_test_strength(raw, marked, names_kept_harm(f), is_missing(f));
    if held == raw {
        return f.clone();
    }
    let held_str = held.as_str();
    let mut out = f.as_object().cloned().unwrap_or_default();
    out.insert("severity".into(), Value::String(held_str.into()));
    note(
        &mut out,
        &format!(
            "held at {held_str} from {severity}: test strength at correct code — its verifiers judged the code it covers correct and the finding's whole content a test weaker than it could be, so it does not hold the verdict"
        ),
    );
    Value::Object(out)
}

#[cfg(test)]
#[path = "test_strength_tests.rs"]
mod tests;
