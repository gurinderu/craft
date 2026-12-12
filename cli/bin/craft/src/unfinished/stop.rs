//! The stop a triage or an audit keeps on the host's limit, filed INCOMPLETE by the native driver's
//! submit that held the run at it, under the same hold of the run's lock, as a review's binary
//! files the stop it keeps (realm @nick/craft, node #946): one record of that stop, keyed to it as
//! `craft <kind> unfinished --run` keys it ([`super::run::filed`]), so whatever meets the same stop
//! again — a recovery of that submit, a driver's own `unfinished` — files no second one.

use std::path::Path;

use craft_review::filing::{StopCause, Writer};
use serde_json::Value;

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

#[cfg(test)]
#[path = "stop_tests.rs"]
mod tests;
