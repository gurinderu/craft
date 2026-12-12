//! The stop of a run whose plain submit was refused because a recovery marked it stopped, filed
//! again in case that recovery's own filing did not land: the recovery marks the run before it
//! files ([`crate::observed::fence`]), so a filing that failed leaves the run marked and unfiled,
//! and the refused submit is where the driver meets it. It is filed under the hold of the run's
//! lock that refused the submit ([`super::lock::submitting`]), so no resume lands between the
//! refusal and the filing, for the cause the mark names, and files a stop once: a review's sends
//! its segment's record when none landed — again, as a retry under the identity its first attempt
//! named, when the recovery's attempt failed, said filed already when the store finds that attempt
//! landed —, a triage's or an audit's files under its stop's identity, the mark aside.

use std::path::Path;

use craft_review::filing::{Again, StopCause, Writer};
use craft_step::claude::lock::Held;
use serde_json::Value;

use crate::observed::fence::Refused;
use crate::unfinished::Kind;
use crate::unfinished::send::said;

/// What filing the stop again did: one line for the answer, and what did not land.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct Refiled {
    pub(crate) line: String,
    pub(crate) lost: Vec<String>,
}

/// A plain submit refused on a run a recovery marked stopped ([`Refused`]), and what filing that
/// stop again did under the same hold of the run's lock.
#[derive(Debug)]
pub(crate) struct Refusal {
    pub(crate) refused: Refused,
    pub(crate) filed: Refiled,
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.refused.fmt(f)
    }
}

impl std::error::Error for Refusal {}

/// The answer's line for a stop whose INCOMPLETE record landed now.
pub(crate) const FILED_NOW: &str = "The stop's INCOMPLETE record was filed now.";
/// The answer's line for a review's stop whose record was in the store already.
pub(crate) const FILED_ALREADY: &str = "The stop's INCOMPLETE record was filed already.";
/// The answer's line for a triage's or an audit's stop whose INCOMPLETE record is in the store.
pub(crate) const IN_STORE: &str = "The stop's INCOMPLETE record is in the run store.";
/// The answer's line for a stop whose record did not land.
pub(crate) const NOT_LANDED: &str =
    "The stop's INCOMPLETE record did not land; what was lost is said below.";

/// The stop of the `kind` run in `run` filed through `w`, under the run's lock the caller holds
/// (`_held`), for the cause the recovery's mark names.
pub(crate) fn refiled(_held: &Held, kind: Kind, run: &Path, w: &dyn Writer) -> Refiled {
    let cause = craft_step::recovered::read(run)
        .map_or(StopCause::Step, |m| crate::unfinished::cause::of_mark(&m));
    let lines = crate::unfinished::stopped_lines(cause);
    if kind == Kind::Review {
        let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        return reviewed(craft_review::filing::unfinished_again(run, &lines, w));
    }
    let filed = crate::unfinished::run::filed(kind, run, &lines, None, w)
        .unwrap_or_else(|e| said(false, "", &[format!("the run record — {e:#}")], ""));
    read(&filed)
}

/// What filing a review's stopped segment again did.
fn reviewed(again: Again) -> Refiled {
    let (line, lost) = match again {
        Again::Landed(lost) => (FILED_NOW.to_owned(), lost),
        Again::Found(lost) => (FILED_ALREADY.to_owned(), lost),
        Again::Failed(lost) => (NOT_LANDED.to_owned(), lost),
        Again::FiledAlready => (FILED_ALREADY.to_owned(), Vec::new()),
        Again::Ended => (
            unfiled("the binary ended this part of the run itself: its own record stands for it"),
            Vec::new(),
        ),
        Again::Aside => (unfiled(craft_review::filing::SET_ASIDE), Vec::new()),
        Again::NoRecord => (unfiled("the run files no record"), Vec::new()),
    };
    Refiled { line, lost }
}

fn unfiled(why: &str) -> String {
    format!("No INCOMPLETE record of the stop was filed now: {why}.")
}

/// What the filing's answer `{filed, lost, why?}` says — a refused submit's filing again, or a
/// recovery's of its stop.
pub(crate) fn read(filed: &Value) -> Refiled {
    let lost: Vec<String> = filed
        .get("lost")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();
    let why = filed.get("why").and_then(Value::as_str).unwrap_or_default();
    // A filing that says why it filed nothing filed nothing to lose: what its answer lost beside
    // it (a recovery's stop mark) is said on its own.
    let line = if filed.get("filed") == Some(&Value::Bool(true)) {
        IN_STORE.to_owned()
    } else if why.is_empty() && !lost.is_empty() {
        NOT_LANDED.to_owned()
    } else {
        unfiled(why)
    };
    Refiled { line, lost }
}

#[cfg(test)]
#[path = "refiled_tests.rs"]
mod tests;
