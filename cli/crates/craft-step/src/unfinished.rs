//! The record of a run the binary never finished, for any kind of run (realm @nick/craft, nodes
//! #551, #638): its driver stopped it, or the binary's start refused one of its arguments. Its
//! verdict is INCOMPLETE and its `notRun` says why, in lines the run store tallies by exact text —
//! [`UNFINISHED`] and the cause's line, or the refused argument's class. The shape is the one the
//! engines' refusal record has always had, so a reader counts it beside those already filed.

use serde_json::{Value, json};

/// The verdict of a run its driver stopped.
pub const INCOMPLETE: &str = "INCOMPLETE";
/// The verdict of a run whose start refused an argument, nothing run.
pub const REFUSED: &str = "INCOMPLETE (argument refused)";

/// What says what a [`record`] files.
#[derive(Debug, Clone, Copy)]
pub struct Unfinished<'a> {
    /// The engine the record is named by: `review`, `triage-findings`, `audit`.
    pub engine: &'a str,
    pub craft_version: &'a str,
    /// The host that ran it: `claude-code` for a Workflow engine.
    pub runtime: &'a str,
    /// [`INCOMPLETE`] or [`REFUSED`].
    pub verdict: &'a str,
    pub not_run: &'a [String],
    /// The output tokens its driver saw spent in its turn, `None` when it saw none.
    pub output_tokens: Option<u64>,
    /// The parent workflow that launched it, `None` when it was not nested.
    pub via: Option<&'a str>,
    /// The driver it names (`cli`, a review driven over the binary), `None` for no such field.
    pub driver: Option<&'a str>,
}

/// The record `u` says.
#[must_use]
pub fn record(u: &Unfinished<'_>) -> Value {
    let mut r = serde_json::Map::new();
    let fields = json!({
        "schemaVersion": 1,
        "runtime": u.runtime,
        "craftVersion": u.craft_version,
        "kind": "workflow",
        "name": u.engine,
        "nested": u.via.is_some(),
        "via": u.via,
        "verdict": u.verdict,
        "findings": {"total": 0, "bySeverity": {"Critical": 0, "High": 0, "Medium": 0, "Low": 0, "Info": 0}},
        "dimensions": [],
        "verification": null,
        "notRun": u.not_run,
        "outputTokens": u.output_tokens,
    });
    if let Value::Object(f) = fields {
        r.extend(f);
    }
    // As the engines name it: what `outputTokens` counts, only when it is a number.
    if u.output_tokens.is_some() {
        r.insert("outputTokensScope".into(), json!("turn-delta"));
    }
    if let Some(d) = u.driver {
        r.insert("driver".into(), json!(d));
    }
    Value::Object(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stopped() -> Unfinished<'static> {
        Unfinished {
            engine: "audit",
            craft_version: "0.62.0",
            runtime: "claude-code",
            verdict: INCOMPLETE,
            not_run: &[],
            output_tokens: None,
            via: None,
            driver: None,
        }
    }

    #[test]
    fn a_stopped_run_is_incomplete_with_nothing_found_and_why_in_not_run() {
        let lines = ["a".to_owned(), "b".to_owned()];
        let r = record(&Unfinished {
            not_run: &lines,
            ..stopped()
        });
        assert_eq!(
            r,
            json!({"schemaVersion": 1, "runtime": "claude-code", "craftVersion": "0.62.0",
                "kind": "workflow", "name": "audit", "nested": false, "via": null,
                "verdict": "INCOMPLETE",
                "findings": {"total": 0, "bySeverity": {"Critical": 0, "High": 0, "Medium": 0, "Low": 0, "Info": 0}},
                "dimensions": [], "verification": null, "notRun": ["a", "b"], "outputTokens": null})
        );
    }

    #[test]
    fn tokens_name_their_scope_a_parent_nests_it_and_a_driver_is_named() {
        let r = record(&Unfinished {
            verdict: REFUSED,
            output_tokens: Some(12),
            via: Some("audit"),
            driver: Some("cli"),
            ..stopped()
        });
        assert_eq!(
            (&r["outputTokens"], &r["outputTokensScope"]),
            (&json!(12), &json!("turn-delta"))
        );
        assert_eq!((&r["nested"], &r["via"]), (&json!(true), &json!("audit")));
        assert_eq!(
            (&r["driver"], &r["verdict"]),
            (&json!("cli"), &json!(REFUSED))
        );
    }
}
