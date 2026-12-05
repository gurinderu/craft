//! How a review whose step was lost ended, as its status says it (realm @nick/craft, nodes #522,
//! #731): the step the binary finished it with — its record filed again when it did not land —, a
//! finished run that kept no step to file its record from, or where an unfinished run stands. The
//! full status and the brief one (for a driver that could not copy the full one) are read alike;
//! `craft review run`'s own recovery, which is this one called in its process, reads the full one.

use serde_json::Value;

/// How the review ended, as its status says it.
#[derive(Debug, PartialEq)]
pub(crate) enum Ended {
    /// The binary ended the run: its finished step (the full status), or its brief status.
    Finished(Value),
    /// The binary finished the run but kept no finished step to file its record from.
    Unrecorded { verdict: String, report: String },
    /// The binary has not ended the run: where it stands, `round N, phase P` ("" when unnamed).
    Standing(String),
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn is_done(v: &Value) -> bool {
    v.get("done").and_then(Value::as_bool) == Some(true)
}

/// Whether a run the binary finished has a record still to land.
fn refiles(status: &Value, filing: &Value) -> bool {
    is_done(status) && text(filing, "record") != "filed"
}

fn unrecorded(status: &Value) -> Ended {
    Ended::Unrecorded {
        verdict: text(status, "verdict").to_owned(),
        report: text(status, "report").to_owned(),
    }
}

/// The ending by the full `status`: a finished run whose record did not land filed again through
/// `refile` (`--resume`), its step kept when that brings a finished one back — never a second,
/// INCOMPLETE record of a run the binary finished; a refile that fails is said in the step's
/// telemetry ([`super::filing::refile_lost`]). A step kept for a run not done is its stop's: the
/// run ends on it only when the status says it is held stopped (`stopped`), else stands where it
/// is. A run the binary finished with no filing — one that records nothing, or whose filing cannot
/// be read — keeps no step to answer by: unrecorded, nothing filed.
pub(crate) fn by_status(status: &Value, refile: impl FnOnce() -> anyhow::Result<Value>) -> Ended {
    let filing = status.get("filing").filter(|f| f.is_object());
    let Some(finished) = filing
        .and_then(|f| f.get("finished"))
        .filter(|f| f.is_object())
    else {
        return if is_done(status) {
            unrecorded(status)
        } else {
            Ended::Standing(standing(status))
        };
    };
    // A step kept while the run is not done is its stop's, but only a run the status says is held
    // stopped ends on it: one gone on past that stop stands where it is.
    if !is_done(status) && !status.get("stopped").is_some_and(Value::is_object) {
        return Ended::Standing(standing(status));
    }
    if !filing.is_some_and(|f| refiles(status, f)) {
        return Ended::Finished(finished.clone());
    }
    Ended::Finished(match refile() {
        Ok(again) if is_done(&again) => again,
        Ok(_) => finished.clone(),
        Err(e) => super::filing::refile_lost(finished.clone(), &e),
    })
}

/// The ending by the brief status `brief`, which embeds no finished step: a finished run whose
/// record did not land filed again through `refile`, then the brief status asked again through
/// `again`, kept when it still names the run's end — a refile that fails said in its telemetry. A
/// run held stopped (a step kept, the run not done, `stopped` true) ends on that stop as the full
/// status ends it, never filed again — one with a step kept but no stop of its own stands; a finished run with no step kept ends on its brief status when that names its
/// end, else unrecorded — nothing filed.
pub(crate) fn by_brief(
    brief: &Value,
    refile: impl FnOnce() -> anyhow::Result<Value>,
    again: impl FnOnce() -> Option<Value>,
) -> Ended {
    let filing = brief.get("filing").filter(|f| f.is_object());
    let kept = filing.is_some_and(|f| f.get("kept") == Some(&Value::Bool(true)));
    if !kept {
        return match (is_done(brief), names_end(brief) && filing.is_none()) {
            (false, _) => Ended::Standing(standing(brief)),
            (true, true) => Ended::Finished(brief.clone()),
            (true, false) => unrecorded(brief),
        };
    }
    if !is_done(brief) {
        return if brief.get("stopped") == Some(&Value::Bool(true)) {
            Ended::Finished(brief.clone())
        } else {
            Ended::Standing(standing(brief))
        };
    }
    if !names_end(brief) {
        return Ended::Standing(standing(brief));
    }
    if !filing.is_some_and(|f| refiles(brief, f)) {
        return Ended::Finished(brief.clone());
    }
    if let Err(e) = refile() {
        return Ended::Finished(super::filing::refile_lost(brief.clone(), &e));
    }
    let kept = |b: &Value| b.pointer("/filing/kept") == Some(&Value::Bool(true)) && names_end(b);
    Ended::Finished(again().filter(kept).unwrap_or_else(|| brief.clone()))
}

/// Whether a brief status names the run's end: its verdict.
fn names_end(brief: &Value) -> bool {
    brief.get("verdict").is_some_and(Value::is_string)
}

/// Where an unfinished run stands as its status says it — `round N, phase P`, each only when
/// named — for a stop that claims no round or phase the binary does not report (realm
/// @nick/craft, node #485).
pub(crate) fn standing(status: &Value) -> String {
    let round = status
        .get("round")
        .and_then(Value::as_u64)
        .filter(|n| *n > 0)
        .map(|n| format!("round {n}"));
    let phase = Some(text(status, "phase"))
        .filter(|p| !p.is_empty() && p.encode_utf16().count() <= 60)
        .filter(|p| !p.chars().any(char::is_control))
        .map(|p| format!("phase {p}"));
    [round, phase]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(", ")
}
