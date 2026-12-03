//! The stop of a run whose plain submit was refused because a recovery marked it stopped, filed
//! again in case that recovery's own filing did not land: the recovery marks the run before it
//! files ([`crate::observed::fence`]), so a filing that failed leaves the run marked and unfiled,
//! and the refused submit is where the driver meets it. The kind's own unfinished filing files it,
//! as `craft <kind> unfinished` does, and files a stop once: a review's files no second record of
//! a segment, a triage's or an audit's files under its stop's identity, the mark aside.

use std::path::Path;

use craft_review::filing::{StopCause, Writer};
use serde_json::Value;

use super::lock::locked;
use crate::unfinished::Kind;
use crate::unfinished::send::said;

/// What filing the stop again did: one line for the answer, and what did not land.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct Refiled {
    pub(crate) line: String,
    pub(crate) lost: Vec<String>,
}

/// The stop of the `kind` run in `run` filed through `w` under the run's lock, its cause a lost
/// step — the one a recovery files when its driver saw no other.
pub(crate) fn refiled(kind: Kind, run: &Path, w: &dyn Writer) -> Refiled {
    let lines = crate::unfinished::stopped_lines(StopCause::Step);
    let filed = locked(run, || {
        crate::unfinished::run::filed(kind, run, &lines, None, w)
    })
    .unwrap_or_else(|e| said(false, "", &[format!("the run record — {e:#}")], ""));
    read(&filed)
}

/// What the filing's answer `{filed, lost, why?}` says.
fn read(filed: &Value) -> Refiled {
    let lost: Vec<String> = filed
        .get("lost")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();
    let why = filed.get("why").and_then(Value::as_str).unwrap_or_default();
    let line = if filed.get("filed") == Some(&Value::Bool(true)) {
        "The stop's INCOMPLETE record is in the run store.".to_owned()
    } else if !lost.is_empty() {
        "The stop's INCOMPLETE record did not land; what was lost is said below.".to_owned()
    } else {
        format!("No INCOMPLETE record of the stop was filed now: {why}.")
    };
    Refiled { line, lost }
}

#[cfg(test)]
#[path = "refiled_tests.rs"]
mod tests;
