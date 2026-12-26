//! The harm a finding names (realm @nick/craft, node #379): the ceiling each harm level allows
//! and the cap that lowers a finding to its level's ceiling; the verified-harm raise is [`raise`].
//! `content/parity/verify-cases.json` holds the golden answers.

mod floor;
pub(crate) mod raise;
mod test_gap;
pub(crate) mod test_strength;

pub(crate) use floor::{floor_note, raise_path_floor};
#[cfg(test)]
pub(crate) use test_gap::PROMISE_FLOOR;
pub use test_gap::is_weak;
pub(crate) use test_gap::{
    promised, raise_weak_floor, reach_is_regression, verifier_lines, weak_floor_note,
};

/// `f` with the pre-verification severity floors ([`raise_path_floor`] and [`raise_weak_floor`])
/// applied, so routing and ledger persistence see the same raised severity as `dedup::prepare`.
pub fn apply_floors(f: &Value) -> Value {
    raise_weak_floor(&raise_path_floor(f))
}

/// Post-raise finalization pipeline shared by `settle::finalize_in` and `harm::raise::claims_cover`:
/// applies [`cap`] unless `strict` spares a maintainability finding, then applies
/// [`test_strength::hold`].
pub fn cap_and_hold(f: &Value, strict: bool) -> Value {
    let capped = if strict && crate::strict::is_maintainability(f) {
        f.clone()
    } else {
        cap(f)
    };
    test_strength::hold(&capped)
}

use craft_kernel::verdict::{HarmLevel, Severity, TestGap, harm_ceiling};
use craft_store::js::JsStr;
use serde_json::{Map, Value};

const REPO_RULE: &str = "repo-rule";
const INTENT_UNMET: &str = "intent-unmet";

/// Lint seeds that report style and idiom: one that names no harm is read as level `none`.
const LINT_SEED_SOURCES: [&str; 4] = ["clippy-pedantic", "statix", "deadnix", "fmt"];

fn ceiling(level: &str) -> Option<&'static str> {
    HarmLevel::parse(level).map(|h| h.ceiling().as_str())
}

fn level_rank(level: &str) -> usize {
    HarmLevel::parse(level).map_or(HarmLevel::ALL.len(), HarmLevel::rank)
}

fn severity_rank(severity: &str) -> Option<usize> {
    Severity::parse(severity).map(Severity::worst_first_rank)
}

fn text<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

/// JavaScript's truthiness, for the fields the engines test that way.
fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Number(n)) => n.as_f64().is_some_and(|x| x != 0.0 && !x.is_nan()),
        Some(Value::Array(_) | Value::Object(_)) => true,
    }
}

/// Whether a cited repository rule names its file and text, both non-empty.
fn rule_cited(rule: Option<&Value>) -> bool {
    let filled = |k| {
        rule.and_then(|r| text(r, k))
            .is_some_and(|s| !s.js_trim().is_empty())
    };
    filled("file") && filled("text")
}

/// The level the cap reads: the finding's own, or `none` for an uncited `repo-rule`, for the tests
/// lens's weak assertion that names no regression, and for a lint seed that names no harm.
fn effective_level(f: &Value) -> Option<&str> {
    let own = text(f, "harmLevel").filter(|l| !l.is_empty());
    if (own == Some(REPO_RULE) && !rule_cited(f.get("repoRule"))) || test_gap::unnamed(f) {
        return Some("none");
    }
    if own.is_some() {
        return own;
    }
    let source = text(f, "source").unwrap_or("");
    (!truthy(f.get("harm")) && LINT_SEED_SOURCES.contains(&source)).then_some("none")
}

fn note(f: &mut Map<String, Value>, why: &str) {
    let old = f
        .get("why")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    f.insert("why".into(), Value::String(format!("{old} ({why})")));
}

/// The most `f` is allowed and why: delegates the ceiling calculation to [`harm_ceiling`].
fn limit(f: &Value) -> Option<(Severity, String)> {
    let harm = effective_level(f).and_then(HarmLevel::parse);
    let test_gap = if test_gap::is_weak(f) {
        TestGap::WeakAssertion
    } else if test_gap::is_missing(f) {
        TestGap::Missing
    } else {
        TestGap::None
    };
    let top = harm_ceiling(harm, test_gap)?;
    let w = top.as_str();
    let reason = match (harm, test_gap) {
        (Some(level), TestGap::WeakAssertion) if level.ceiling() > Severity::Medium => {
            format!(
                "weak assertion, harm level {}: the test is the missing guard, not the defect, so at most {w}",
                level.as_str()
            )
        }
        (None, TestGap::WeakAssertion) => {
            format!("weak assertion naming no known harm level: at most {w}")
        }
        (Some(HarmLevel::IntentUnmet), TestGap::Missing) => {
            format!(
                "missing test, harm level {}: a test gap on intent-unmet is at most {w}",
                HarmLevel::IntentUnmet.as_str()
            )
        }
        (Some(level), _) if test_gap::unnamed(f) => format!(
            "a weak assertion naming no regression is read as harm level {}, which allows at most {w}",
            level.as_str()
        ),
        (Some(level), _) => format!("harm level {} allows at most {w}", level.as_str()),
        (None, TestGap::None | TestGap::Missing) => return None,
    };
    Some((top, reason))
}

/// `f` lowered to its harm level's ceiling, with a note saying so; unchanged when it names no
/// known level or already sits at or below the ceiling.
pub(crate) fn cap(f: &Value) -> Value {
    let Some((top, reason)) = limit(f) else {
        return f.clone();
    };
    let severity = text(f, "severity").unwrap_or("");
    let worse = Severity::parse(severity).is_some_and(|at| at > top);
    let mut out = f.as_object().cloned().unwrap_or_default();
    if worse {
        let top_str = top.as_str();
        let why = format!("lowered to {top_str} from {severity}: harm cap — {reason}");
        out.insert("severity".into(), Value::String(top_str.to_owned()));
        note(&mut out, &why);
    }
    Value::Object(out)
}
