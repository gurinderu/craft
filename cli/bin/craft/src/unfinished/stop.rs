//! The stop a triage or an audit keeps on the host's limit, filed INCOMPLETE by the submit that
//! held the run at it — the native drivers', the Claude Code driver's — under its hold of the run's
//! lock, or by a recovery of that submit, as a review's binary files the stop it keeps (realm
//! @nick/craft, node #946): one record of that stop, keyed to it as `craft <kind> unfinished --run`
//! keys it ([`super::run::filed`]), so whatever meets the same stop again files no second one.

use std::path::Path;

use craft_review::filing::{StopCause, Writer};
use serde_json::{Value, json};

use super::Kind;
use super::send::said;

pub(crate) use craft_step::unfinished::STOP_FILING as FILING;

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

/// `step` noting in its telemetry what `filed` lost — a record waiting in a filing intent retained
/// over a conflict among it, with the store's remedy ([`craft_step::unfinished::stop_said`]) —, so
/// it is said with the step's own losses.
pub(crate) fn noted(step: &mut Value, filed: &Value) {
    let lost: Vec<Value> = craft_step::unfinished::stop_said(filed)
        .1
        .into_iter()
        .map(Value::String)
        .collect();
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

/// A submit's `step` on the `kind` run in `run`, under the hold of the run's lock its caller took
/// — the native drivers', the Claude Code driver's (`--observed`) and a recovery's refile alike: a
/// `resume` first files the stop on the host's limit the run still holds — the submit that kept it
/// may have died before it filed it —, then a stop on the limit the step keeps is filed (realm
/// @nick/craft, node #946); what either lost is said in the step's telemetry, and what the first
/// did is carried by the step's error when the step fails ([`FiledBefore`]).
///
/// # Errors
/// As `step`, with [`FiledBefore`] as its context when the filing before it said something.
pub(crate) fn stepped_on(
    (kind, run, resume): (Kind, &Path, bool),
    w: &dyn Writer,
    step: impl FnOnce() -> anyhow::Result<Value>,
) -> anyhow::Result<Value> {
    let before = resume.then(|| filed_held(kind, run, w)).flatten();
    let mut next = step().map_err(|e| match before.as_ref().and_then(FiledBefore::of) {
        Some(filed) => e.context(filed),
        None => e,
    })?;
    if let Some(filed) = &before {
        noted(&mut next, filed);
    }
    filed_on(kind, run, &mut next, w);
    Ok(next)
}

/// What a resume's filing of the stop its run held did, carried by the error of the step that
/// failed after it: the line saying it, and what did not land — so a resume refused or lost after
/// that filing says it filed the stop, and what it lost is not lost unseen.
#[derive(Debug)]
pub(crate) struct FiledBefore {
    pub(crate) line: String,
    pub(crate) lost: Vec<String>,
}

impl FiledBefore {
    /// What `filed` said, when it filed the stop now or lost a write; `None` when it filed nothing
    /// new — the store found the stop's record filed already (`already`).
    fn of(filed: &Value) -> Option<Self> {
        let (line, lost) = craft_step::unfinished::stop_said(filed);
        let landed = filed.get("filed") == Some(&Value::Bool(true))
            && filed.get("already") != Some(&Value::Bool(true));
        (landed || !lost.is_empty()).then_some(Self { line, lost })
    }
}

impl std::fmt::Display for FiledBefore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "before this step, {}", self.line)?;
        for lost in &self.lost {
            write!(f, " Lost: {lost}.")?;
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "stop_tests.rs"]
mod tests;
