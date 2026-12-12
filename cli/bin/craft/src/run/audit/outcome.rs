//! What the binary's last step says of an audit: stopped, or a pass complete or not, said line by
//! line; a step naming no verdict or a report that cannot be read is no pass at all.
use serde_json::Value;

use crate::run::report::text;

/// What the binary's last step says of the audit.
pub(super) enum Outcome {
    /// The binary stopped it before its pass ended: what stopped it.
    Stopped(String),
    /// The pass ended; complete when it read every file and judged every finding it had to.
    Pass { complete: bool, lines: Vec<String> },
}

pub(super) fn outcome(step: &Value) -> Result<Outcome, String> {
    if let Some(stop) = step.get("stopped").filter(|s| s.is_object()) {
        let said = serde_json::from_value::<craft_step::stop::Stop>(stop.clone())
            .map_or_else(|_| "stopped by the binary".to_owned(), |s| s.note());
        return Ok(Outcome::Stopped(said));
    }
    let verdict = text(step, "verdict");
    if verdict.is_empty() {
        return Err("the finished step names no verdict".into());
    }
    let report = text(step, "report");
    if report.is_empty() {
        return Err("the finished step names no report".into());
    }
    std::fs::read_to_string(report).map_err(|e| format!("cannot read the report {report}: {e}"))?;
    let unread = step.get("unread");
    let unjudged = unjudged(step);
    let complete = !verdict.contains("INCOMPLETE") && !leaves_work(step);
    let mut lines = vec![format!(
        "The audit is {}. Its verdict: {verdict}.\nIts report is {report}.",
        if complete { "complete" } else { "INCOMPLETE" }
    )];
    // The mechanical gate's line: red, it ended the audit; unknown, it holds the verdict.
    let gate = text(step, "line");
    if !gate.is_empty() {
        lines.push(gate.to_owned());
    }
    if let Some(u) = unread {
        lines.push(format!(
            "{} file(s) were left unread, listed in {}.",
            u.get("count").and_then(Value::as_u64).unwrap_or(0),
            text(u, "file")
        ));
    }
    if unjudged > 0 {
        lines.push(format!(
            "{unjudged} finding(s) at Medium or above were left unjudged."
        ));
    }
    let dims: Vec<&str> = step
        .get("dimensionsNotRun")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    if !dims.is_empty() {
        lines.push(format!("Dimensions NOT RUN:\n- {}", dims.join("\n- ")));
    }
    if let Some(held) = step.get("unverifiedLow") {
        lines.push(format!(
            "{} unverified Low and Info finding(s) are held apart in {}.",
            held.get("count").and_then(Value::as_u64).unwrap_or(0),
            text(held, "file")
        ));
    }
    for (key, head) in [
        ("degraded", "Part of the audit ran weaker than asked:"),
        ("notes", "The audit noted:"),
    ] {
        let said: Vec<&str> = step
            .get(key)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        if !said.is_empty() {
            // Each note's later lines indented under its bullet (realm @nick/craft, node #884).
            let said: Vec<String> = said
                .iter()
                .map(|n| craft_review::plain::indented(n))
                .collect();
            lines.push(format!("{head}\n- {}", said.join("\n- ")));
        }
    }
    Ok(Outcome::Pass { complete, lines })
}

/// How many findings at Medium or above a finished pass left unjudged.
fn unjudged(step: &Value) -> u64 {
    step.get("unjudged").and_then(Value::as_u64).unwrap_or(0)
}

/// Whether a finished audit left files unread, findings unjudged or a dimension it could have run
/// (its verdict then INCOMPLETE), which a resume reads, judges or runs.
pub(super) fn leaves_work(step: &Value) -> bool {
    step.get("unread").is_some()
        || unjudged(step) > 0
        || text(step, "verdict").contains("INCOMPLETE")
}
