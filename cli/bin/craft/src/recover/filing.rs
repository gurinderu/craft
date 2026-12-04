//! A write a recovery made that did not land, said where the driver reads the telemetry's losses.

use serde_json::{Map, Value, json};

/// `step` with a refile of its record that did not land said in its telemetry (`filing.lost`), as
/// the host driver notes it: the answer says why the record did not land.
pub(crate) fn refile_lost(mut step: Value, e: &anyhow::Error) -> Value {
    let Some(obj) = step.as_object_mut() else {
        return step;
    };
    let filing = obj.entry("filing").or_insert_with(|| json!({}));
    if !filing.is_object() {
        *filing = json!({});
    }
    if let Some(f) = filing.as_object_mut() {
        lost(f, &format!("the record's refiling — {e:#}"));
    }
    step
}

/// `line` added to the `lost` lines of `said`, a filing's answer.
pub(super) fn lost(said: &mut Map<String, Value>, line: &str) {
    let lost = said.entry("lost").or_insert_with(|| json!([]));
    match lost.as_array_mut() {
        Some(lines) => lines.push(json!(line)),
        None => *lost = json!([line]),
    }
}
