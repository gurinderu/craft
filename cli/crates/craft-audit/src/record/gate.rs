//! The mechanical gate as an audit's run record carries it.

use craft_review::gate::Status;
use serde_json::{Value, json};

use crate::state::AuditState;

/// The gate as the store's records carry it: its worst status — `fail`, `unknown`, `pass`, else
/// `nothing` —, each profile's track with its seeds, and why none ran when it was turned off;
/// null when no profile of the audit has one.
pub(super) fn record(s: &AuditState) -> Value {
    let g = &s.gate;
    if g.tracks.is_empty() && g.skipped.is_empty() {
        return Value::Null;
    }
    let has = |st: Status| g.tracks.iter().any(|t| t.status == st);
    let status = [Status::Fail, Status::Unknown, Status::Pass]
        .into_iter()
        .find(|st| has(*st))
        .map_or(
            if g.skipped.is_empty() {
                "nothing"
            } else {
                "skipped"
            },
            status_word,
        );
    let tracks: Vec<Value> = g
        .tracks
        .iter()
        .map(|t| json!({"profile": t.profile, "status": status_word(t.status), "seeds": t.seeds}))
        .collect();
    let mut out = json!({"status": status, "tracks": tracks});
    if let (false, Some(o)) = (g.skipped.is_empty(), out.as_object_mut()) {
        o.insert("skipped".into(), json!(g.skipped));
    }
    out
}

fn status_word(s: Status) -> &'static str {
    match s {
        Status::Pass => "pass",
        Status::Fail => "fail",
        Status::Unknown => "unknown",
        Status::Nothing => "nothing",
    }
}
