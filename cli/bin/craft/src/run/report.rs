//! The answer `craft review run` prints, as the review's other drivers print it (integrations/shared/cli-review-verdict.mjs):
//! a `## Verdict` block whose first line is the verdict, marked with its glyph, then where the report
//! is, what publishing on the PR did, how the run ran weaker than asked, its stop and how to resume
//! it; a `## Not run` section when `notRun` names anything beyond the verdict line; the report's
//! memory part verbatim; and a `## Findings` list, one line each. A parent reads
//! the stop by `stopped: usage limit reached (<text>)` (realm @nick/craft, nodes #298, #453), and
//! the pace's give-up on the request rate by `stopped: <its text>` (node #889).

use craft_store::js::JsStr;
use std::collections::HashMap;

use serde_json::Value;

/// A step's text field, "" when absent.
pub(super) fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or_default()
}

/// A non-negative whole number, 0 for anything else.
fn tally(v: Option<&Value>) -> u64 {
    v.and_then(Value::as_u64).unwrap_or(0)
}

/// `s` as one plain line ([`craft_review::plain::line`]): its escape sequences and control
/// characters dropped, a whitespace control read as a space, whitespace runs as one space, trimmed.
pub(super) fn one_line(s: &str) -> String {
    craft_review::plain::line(s)
}

/// The line with its verdict's glyph, unless it opens with one already.
fn marked(line: &str) -> String {
    if !line.starts_with(|c: char| c.is_ascii_alphabetic()) {
        return line.to_owned();
    }
    let word = line.split(|c: char| !c.is_ascii_alphanumeric()).next();
    let clean = !line.contains("INCOMPLETE") && !line.contains("PARTIAL COVERAGE");
    match word {
        Some("Block") => format!("⛔ {line}"),
        Some("Approve") if clean => format!("✅ {line}"),
        _ => format!("⚠️ {line}"),
    }
}

fn block(line: &str, rest: &[String]) -> String {
    let mut out = vec!["## Verdict".to_owned(), String::new(), marked(line)];
    for r in rest {
        out.push(String::new());
        out.push(r.clone());
    }
    out.join("\n")
}

/// A run that did not finish: INCOMPLETE, and why — often what a host or the binary said, plain
/// line by line and every line after its first indented, so none passes for the answer's own
/// ([`craft_review::plain::indented`], realm @nick/craft, node #884).
pub(crate) fn stopped_answer(why: &str) -> String {
    block(
        &format!("INCOMPLETE — {}", craft_review::plain::indented(why)),
        &[],
    )
}

/// How to resume a stopped run: `again`, this command on it — never the step protocol's submit,
/// which no one at a terminal goes on with (realm @nick/craft, node #856).
pub(crate) fn resume_hint(again: &str) -> String {
    format!("To resume it once agents can answer again: {again}.")
}

/// What came of publishing on the PR; nothing for a run that published nothing.
fn publication(step: &Value) -> Vec<String> {
    let Some(p) = step.get("prComments").filter(|p| p.is_object()) else {
        return Vec::new();
    };
    // gh's words, plain: compared and said as the answer shows them.
    let error = one_line(text(p, "error"));
    let (posted, already) = (tally(p.get("posted")), tally(p.get("already")));
    let requested = tally(p.get("requested"));
    let mark = if !error.is_empty() || posted + already < requested {
        "⚠️ "
    } else {
        ""
    };
    let reason = one_line(text(p, "reason"));
    let gh = if !error.is_empty() && error != reason {
        format!(" (gh: {error})")
    } else {
        String::new()
    };
    let mut out = vec![format!(
        "{mark}PR comments: {posted} of {requested} defect(s) posted, {already} already on the PR — {reason}{gh}."
    )];
    let unjudged = step
        .get("sorting")
        .map_or_default(|s| text(s, "inDiffNote"));
    if !unjudged.is_empty() {
        out.push(format!("⚠️ {}.", one_line(unjudged)));
    }
    let held = tally(step.get("sorting").and_then(|s| s.get("doubtful")));
    if held > 0 {
        out.push(format!("Doubtful: {held} finding(s) held back from the PR — the report's Doubtful section lists them for the human to choose; post a chosen one only through `craft review post` (the craft:addressing-findings skill runs it)."));
    }
    out
}

/// The binary's stop as a parent reads it, "" when the run did not stop.
fn stop_note(step: &Value) -> String {
    let Some(s) = step.get("stopped").filter(|s| s.is_object()) else {
        return String::new();
    };
    let said = one_line(text(s, "text"));
    match text(s, "cause") {
        _ if said.is_empty() => String::new(),
        "limit" => format!("stopped: {}", craft_step::stop::limit_cause(&said)),
        "deaths" => format!("stopped: {said}"),
        _ => String::new(),
    }
}

fn strings(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array).map_or_default(|a| {
        a.iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect()
    })
}

/// What did not run, as a `## Not run` section; empty when `step["notRun"]` adds nothing beyond
/// `line` (blank rows and rows `line` already carries — such as a stop's or coverage exit's own
/// message — are dropped, since every string contains `""`).
fn not_run_section(step: &Value, line: &str) -> String {
    let rows: Vec<String> = strings(step.get("notRun"))
        .into_iter()
        .map(|n| one_line(&n))
        .filter(|n| !line.contains(n.as_str()))
        .map(|n| format!("- {n}"))
        .collect();
    if rows.is_empty() {
        return String::new();
    }
    format!("## Not run\n\n{}\n\n", rows.join("\n"))
}

/// The finished run: its verdict line, where its report is, what did not run, and its findings.
pub(crate) fn finished_answer(step: &Value, again: &str) -> String {
    let run = text(step, "run");
    // The verdict line carries what the gate's tools and the stop said: plain on the terminal.
    let line = one_line(match text(step, "line") {
        "" => text(step, "verdict"),
        l => l,
    });
    let line = line.as_str();
    let mut rest = vec![format!(
        "The report is {} — read that file for the findings (run {run}).",
        text(step, "report")
    )];
    rest.extend(publication(step));
    if let Some(line) = step.get("worktree").and_then(Value::as_str) {
        rest.push(format!("{line}."));
    }
    let notes = strings(step.get("degraded"));
    if !notes.is_empty() {
        let mut d = vec!["⚠️ Degraded: part of this review ran weaker than asked — the report's Degraded section says how.".to_owned()];
        d.extend(notes.iter().map(|n| format!("- {}", one_line(n))));
        rest.push(d.join("\n"));
    }
    let stopped = stop_note(step);
    if !stopped.is_empty() && !line.contains(&stopped) {
        rest.push(format!("{stopped}."));
    }
    if step.get("stopped").is_some_and(Value::is_object) {
        rest.push(resume_hint(again));
    }
    let not_run = not_run_section(step, line);
    // The memory part ends with the tool finding titles, which keep their words verbatim: plain
    // here, line by line, as the triage's and the audit's answers are.
    let memory = craft_review::plain::block(text(step, "memorySections").js_trim());
    let memory = if memory.is_empty() {
        String::new()
    } else {
        format!("{memory}\n\n")
    };
    format!(
        "{}\n\n{not_run}{memory}{}",
        block(line, &rest),
        super::findings::list(step)
    )
}

/// Whether a finished run's work was cut short: INCOMPLETE anywhere in its verdict, unless it
/// ended on nothing to review.
pub(crate) fn cut_short(verdict: &str) -> bool {
    const NOTHING: [&str; 2] = [
        "INCOMPLETE (empty diff)",
        "INCOMPLETE (no language profile)",
    ];
    verdict.contains("INCOMPLETE") && !NOTHING.contains(&verdict.js_trim())
}

/// How many distinct error lines the section names.
const SAID_SHOWN: usize = 3;

/// The distinct lines of `said`, the most frequent first, at most three, each with its count.
fn said_rows(said: &HashMap<String, u64>) -> String {
    let mut lines: Vec<(&String, &u64)> = said.iter().collect();
    lines.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
    let rows: Vec<String> = lines
        .into_iter()
        .take(SAID_SHOWN)
        .map(|(line, n)| format!("- {n} task(s): `{}`", line.replace('`', "'")))
        .collect();
    rows.join("\n")
}

/// What the run's dead agents last wrote, and apart from them why the agents that answered they
/// could not look could not (realm @nick/craft, node #858); "" when none was heard.
pub(crate) fn said_section(said: &HashMap<String, u64>, blocked: &HashMap<String, u64>) -> String {
    let parts: Vec<String> = [
        ("The tasks that gave no answer last wrote", said),
        ("The tasks that answered they could not look said", blocked),
    ]
    .into_iter()
    .filter(|(_, lines)| !lines.is_empty())
    .map(|(title, lines)| format!("{title}:\n\n{}", said_rows(lines)))
    .collect();
    if parts.is_empty() {
        return String::new();
    }
    format!("## What the agents said\n\n{}", parts.join("\n\n"))
}

#[cfg(test)]
#[path = "report_tests.rs"]
mod tests;
