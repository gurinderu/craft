//! The stop a triage or an audit keeps on the host's limit, filed INCOMPLETE by the native driver's
//! submit that held the run at it, under the same hold of the run's lock, as a review's binary
//! files the stop it keeps (realm @nick/craft, node #946): one record of that stop, keyed to it as
//! `craft <kind> unfinished --run` keys it ([`super::run::filed`]), so whatever meets the same stop
//! again — a recovery of that submit, a driver's own `unfinished` — files no second one.

use std::path::Path;

use craft_review::filing::{StopCause, Writer};
use serde_json::{Value, json};

use super::Kind;
use super::send::said;

/// Where the step names what filing its stop did: `{filed, file?, lost, why?}`.
pub(crate) const FILING: &str = "stopFiling";

/// The cause of a stop the binary keeps on the host's limit `text`: the pace's give-up on the
/// request rate names itself (realm @nick/craft, node #921), any other is the usage limit.
fn cause(text: &str) -> StopCause {
    if craft_step::stop::rate_given_up(text) {
        StopCause::Rate
    } else {
        StopCause::Limit
    }
}

/// The `notRun` lines of the stop on the host's limit `step` names; `None` when it names none.
pub(crate) fn lines(step: &Value) -> Option<Vec<String>> {
    let held = step.get("stopped").filter(|s| s["cause"] == "limit")?;
    Some(super::stopped_lines(cause(
        held["text"].as_str().unwrap_or_default(),
    )))
}

/// Files the stop `step` names for the `kind` run in `dir` through `w`, and names in `step` what
/// that did ([`FILING`]); a step with no stop on the limit is left as it is.
pub(crate) fn filed_on(kind: Kind, dir: &Path, step: &mut Value, w: &dyn Writer) {
    let Some(lines) = lines(step) else {
        return;
    };
    let filed = super::run::filed(kind, dir, &lines, None, w)
        .unwrap_or_else(|e| said(false, "", &[format!("the run record — {e:#}")], ""));
    if let Some(o) = step.as_object_mut() {
        o.insert(FILING.into(), filed);
    }
}

/// The `notRun` lines of the stop on the host's limit the `kind` run's state in `dir` holds now;
/// `None` when it holds none.
fn held(kind: Kind, dir: &Path) -> Option<Vec<String>> {
    let stop = match kind {
        Kind::Triage => craft_triage::state::load(dir).ok()?.stopped,
        Kind::Audit => craft_audit::state::load(dir).ok()?.stopped,
        Kind::Review => None,
    }?;
    (stop.cause == craft_step::stop::Cause::Limit).then(|| super::stopped_lines(cause(&stop.text)))
}

/// Files the stop on the host's limit the `kind` run's state in `dir` holds now — read under the
/// run's lock its caller holds, so a run moved on since files nothing —, through `w`: that stop's
/// one record whoever filed it before, or in case the submit that kept it died before it filed
/// it; what that did, `None` when the state holds no such stop (realm @nick/craft, node #946).
pub(crate) fn filed_held(kind: Kind, dir: &Path, w: &dyn Writer) -> Option<Value> {
    let lines = held(kind, dir)?;
    Some(
        super::run::filed(kind, dir, &lines, None, w)
            .unwrap_or_else(|e| said(false, "", &[format!("the run record — {e:#}")], "")),
    )
}

/// `step` noting in its telemetry what `filed` lost, so it is said with the step's own losses.
pub(crate) fn noted(step: &mut Value, filed: &Value) {
    let lost: Vec<Value> = filed
        .get("lost")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if lost.is_empty() {
        return;
    }
    let Some(o) = step.as_object_mut() else {
        return;
    };
    let filing = o.entry("filing").or_insert_with(|| json!({}));
    if let Some(kept) = filing
        .as_object_mut()
        .map(|f| f.entry("lost").or_insert_with(|| json!([])))
        .and_then(Value::as_array_mut)
    {
        kept.extend(lost);
    }
}

#[cfg(test)]
#[path = "stop_tests.rs"]
mod tests;
