//! The answer the Claude Code `triage-findings` Workflow returns for a run the binary ended, which
//! the binary words and prints on the step — the finished step, or the status of a run it ended or
//! holds stopped — so the driver hands it on as it is (realm @nick/craft, node #562, B13): where
//! the plan is with its summary, the text of a plan that failed, or the stop and how to resume it
//! with the Workflow; then each write that did not land and what the run noted. Held to the
//! JavaScript it replaced by `content/parity/triage-answer-cases.json`, frozen golden data.

use craft_store::js::JsStr;
use serde_json::Value;

/// The engine a stopped run is resumed with.
const ENGINE: &str = "triage-findings";

/// `out` with the Workflow's `answer` beside what it says, when it says a run the binary ended:
/// done, or held stopped.
#[must_use]
pub fn with_answer(mut out: Value) -> Value {
    if let Some(answer) = answer(&out)
        && let Some(o) = out.as_object_mut()
    {
        // What agents, hosts and the repository put in it reaches the session plain line by line
        // (realm @nick/craft, nodes #858, #884); the Workflow spells what is left as it returns it.
        o.insert(
            "answer".into(),
            Value::String(craft_store::plain::block(&answer)),
        );
    }
    out
}

/// The answer of the run `v` says ended; `None` while it goes on, or for a finished step naming
/// no plan file a driver could read.
fn answer(v: &Value) -> Option<String> {
    let stopped = v.get("stopped").is_some_and(Value::is_object);
    let done = v.get("done") == Some(&Value::Bool(true));
    let run = text(v, "run");
    if stopped {
        // A status held stopped says the stop as the finished step would.
        let line = if done {
            text(v, "line").to_owned()
        } else {
            stop_note(&v["stopped"])
        };
        return Some(stopped_answer(v, run, &line));
    }
    if !done {
        return None;
    }
    let plan = text(v, "planFile");
    if !absolute(plan) {
        return None;
    }
    let failed = text(v, "failed");
    let (head, first) = if failed.is_empty() {
        (
            format!(
                "The plan is {plan} — read that file for the plan (`plan_markdown`), the triage ledger (`ledger`) and the issues to file (`issues`) (run {run})."
            ),
            text(v, "summary").js_trim().to_owned(),
        )
    } else {
        (
            failed.to_owned(),
            format!("The plan file {plan} holds the same (run {run})."),
        )
    };
    let mut notes = vec![first];
    notes.extend(finished_notes(v));
    Some(with_notes(&format!("## Triage\n\n{head}"), &notes))
}

/// The answer of a run the binary held on the usage limit, `line` saying why: INCOMPLETE, where it
/// is and how to resume it with the Workflow, and what filing the stop's INCOMPLETE record did
/// when the step says it (realm @nick/craft, node #946).
fn stopped_answer(v: &Value, run: &str, line: &str) -> String {
    // One line, whatever a host or the gate put in it, as the drivers' INCOMPLETE line says it.
    let line = craft_store::plain::line(line);
    let why = if line.is_empty() {
        "the run stopped"
    } else {
        &line
    };
    let head = format!(
        "## Triage\n\n⚠️ INCOMPLETE — {why}. The run is in {run}. To resume it once agents can answer again: the Workflow `craft:{ENGINE} run={run}` alone."
    );
    let filed = v
        .get(craft_step::unfinished::STOP_FILING)
        .map(craft_step::unfinished::stop_said);
    let (said, lost) = filed.unwrap_or_default();
    let mut notes = vec![said];
    notes.extend(notes_losing(v, lost));
    with_notes(&head, &notes)
}

/// The binary's stop as the answer says it — the request rate's give-up in its own words —, ""
/// for a stop it does not name.
fn stop_note(s: &Value) -> String {
    let said = text(s, "text");
    match text(s, "cause") {
        _ if said.is_empty() => String::new(),
        "limit" => format!("stopped: {}", craft_step::stop::limit_cause(said)),
        "deaths" => format!("stopped: {said}"),
        _ => String::new(),
    }
}

/// Each write that did not land, as one section, then what the run noted.
fn finished_notes(v: &Value) -> Vec<String> {
    notes_losing(v, Vec::new())
}

/// [`finished_notes`], `more` lost beside what the step's filing lost.
fn notes_losing(v: &Value, more: Vec<String>) -> Vec<String> {
    let mut lost = strings(
        v.get("filing")
            .filter(|f| f.is_object())
            .and_then(|f| f.get("lost")),
    );
    lost.extend(more);
    let mut out = vec![craft_store::lost::section(&lost).js_trim().to_owned()];
    // Each note's later lines indented, so none passes for a line of the answer's own (realm
    // @nick/craft, node #884).
    out.extend(
        strings(v.get("notes"))
            .iter()
            .map(|n| craft_store::plain::indented(n)),
    );
    out
}

/// `answer`, then each note that says something, a blank line between.
fn with_notes(answer: &str, notes: &[String]) -> String {
    std::iter::once(answer)
        .chain(notes.iter().map(String::as_str).filter(|n| !n.is_empty()))
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// A path an agent can quote: absolute, by Unix's or Windows' reading, with no control character.
fn absolute(p: &str) -> bool {
    let windows = matches!(
        p.as_bytes(),
        [drive, b':', b'\\' | b'/', ..] if drive.is_ascii_alphabetic()
    );
    (p.starts_with('/') || windows) && !p.chars().any(|c| c < ' ' || c == '\u{7f}')
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn strings(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
#[path = "answer_tests.rs"]
mod tests;
