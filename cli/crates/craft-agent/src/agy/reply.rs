//! Only the final result counts. A headless refusal need not fail the process
//! or even its result (realm @nick/craft, node #995).

use std::process::Output;

use serde_json::Value;

use crate::{AgentError, AgentReply, Spent, Usage};

fn usage(raw: &Value) -> Option<Usage> {
    let input = raw.get("input_tokens")?.as_u64()?;
    let output = raw.get("output_tokens")?.as_u64()?;
    let cache_read = raw
        .get("cache_read_tokens")
        .map_or(Some(0), Value::as_u64)?;
    let total = input.checked_add(output)?;
    if raw
        .get("total_tokens")
        .is_some_and(|v| v.as_u64() != Some(total))
    {
        return None;
    }
    Some(Usage {
        input: input.checked_sub(cache_read)?,
        output,
        cache_read,
        cache_write: 0,
    })
}

const APPROVAL: &str = "Tool requires approval";

fn name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.')
}

// Keep target identifiers out of both the word scan and the sentence splitter.
fn notice_text(line: &str) -> String {
    let lower = line.to_ascii_lowercase();
    let mut text = String::with_capacity(line.len());
    let mut previous = "";
    for part in lower.split_inclusive(|c| !name_char(c)) {
        let token = part.trim_end_matches(|c| !name_char(c) || c == '.');
        let tail = part.strip_prefix(token).unwrap_or_default();
        if !token.is_empty() {
            previous = match previous {
                "for" if !permission(token) => "id",
                "tool" if token.contains(['_', '-', '.']) && token != "soft-denied" => "id",
                _ if token == "request-review" => "mode",
                _ => token,
            };
            text.push_str(previous);
        }
        text.push_str(tail);
        if tail.contains(['.', ';', ',', '!', '?', ':']) {
            previous = "";
        }
    }
    text
}

#[derive(Clone, Copy)]
enum NoticeUse {
    Veto,
    Redact,
}

fn notice(line: &str, purpose: NoticeUse) -> bool {
    notice_text(line)
        .split_inclusive(['.', '!', '?'])
        .any(|sentence| {
            let mut subject = false;
            sentence.split([';', ',']).any(|clause| {
                subject = words(clause).any(permission) || (subject && continuation(clause));
                refusal(clause, subject, purpose)
            })
        })
}

fn quit_diagnostics(message: &str) -> String {
    let message = super::page::diagnostics(message);
    let mut safe = String::new();
    for line in message.split_inclusive('\n') {
        if notice(line, NoticeUse::Redact) {
            safe.push_str(APPROVAL);
            if line.ends_with('\n') {
                safe.push('\n');
            }
        } else {
            safe.push_str(line);
        }
    }
    safe
}

fn word<'a>(input: &mut &'a str) -> Option<&'a str> {
    let separator = |c: char| !c.is_ascii_alphabetic();
    let text = input.trim_start_matches(separator);
    let (token, rest) = text.split_once(separator).unwrap_or((text, ""));
    *input = rest;
    (!token.is_empty()).then_some(token)
}

fn words(mut line: &str) -> impl Iterator<Item = &str> {
    std::iter::from_fn(move || word(&mut line))
}

#[test]
fn notice_words_end_even_after_trailing_separators() {
    assert!(words("… permission_not_granted: \t").eq(["permission", "not", "granted"]));
}

fn permission(word: &str) -> bool {
    matches!(
        word,
        "permission" | "permissions" | "approval" | "confirmation" | "consent"
    )
}

fn requirement(word: &str) -> bool {
    matches!(word, "required" | "needed")
}

fn predicate<'a>(rest: &mut &'a str) -> Option<&'a str> {
    match word(rest) {
        Some("is" | "was" | "are" | "were") => word(rest),
        token => token,
    }
}

fn continuation(mut rest: &str) -> bool {
    if matches!(words(rest).next(), Some("but" | "and")) {
        word(&mut rest);
    }
    let mut next = predicate(&mut rest);
    if next == Some("still") {
        next = word(&mut rest);
    }
    next == Some("pending") || next.is_some_and(requirement)
}

fn after_target(mut rest: &str) -> &str {
    if words(rest).next() == Some("for") {
        word(&mut rest);
        word(&mut rest);
    }
    rest
}

fn resolved_request(tokens: &mut &str) -> bool {
    let mut rest = after_target(tokens);
    let resolved = match predicate(&mut rest) {
        // "request granted" ends a notice; "granted permission for X"
        // starts a separate one, leaving the preceding request outstanding.
        Some("granted" | "approved") => {
            let mut next = words(rest);
            !(next.next().is_some_and(permission)
                && matches!(next.next(), None | Some("for" | "to")))
        }
        Some("completed") => true,
        Some("not") => word(&mut rest).is_some_and(requirement),
        _ => false,
    };
    if resolved {
        *tokens = rest;
    }
    resolved
}

fn refusal(line: &str, subject: bool, purpose: NoticeUse) -> bool {
    let has = |set: &[&str]| words(line).any(|w| set.contains(&w));
    if has(&["allow", "approve", "confirm"]) && (line.contains('?') || has(&["please", "to"])) {
        return true;
    }
    // A bare refusal vetoes success. On failure it can be the provider's own diagnostic.
    if matches!(purpose, NoticeUse::Redact) && !subject && !has(&["tool", "soft"]) {
        return false;
    }
    if has(&[
        "denied",
        "denial",
        "blocked",
        "forbidden",
        "refused",
        "rejected",
        "disallowed",
    ]) {
        return true;
    }
    let mut pending = line.contains('?') || has(&["cannot", "missing", "unable", "without"]);
    let mut negated = has(&["never", "cannot", "isn", "wasn", "must"]);
    let grant = has(&[
        "allow",
        "allowed",
        "permitted",
        "approved",
        "granted",
        "authorized",
    ]);

    // Consume only the waived requirement or resolved request. A second
    // notice can follow on the same line without any punctuation.
    let mut tokens = line;
    while let Some(token) = word(&mut tokens) {
        let mut rest = tokens;
        match token {
            "no" if word(&mut rest).is_some_and(permission) => {
                if words(rest).next() == Some("request") {
                    word(&mut rest);
                }
                rest = after_target(rest);
                if !predicate(&mut rest).is_some_and(requirement) {
                    return true;
                }
                tokens = rest;
            }
            "not" if word(&mut rest).is_some_and(requirement) => tokens = rest,
            "not" => negated = true,
            "request" if resolved_request(&mut tokens) => {}
            "ask" | "asking" | "needs" | "needed" | "requires" | "required" | "request"
            | "requested" | "requesting" | "awaiting" | "pending" | "waiting" => pending = true,
            _ => {}
        }
    }
    (negated && grant) || (subject && pending)
}

fn tool_error(info: &Value) -> String {
    let name = info
        .get("name")
        .and_then(Value::as_str)
        .filter(|s| (1..=64).contains(&s.len()) && s.chars().all(name_char));
    match name {
        Some(name) => format!("agy reported a tool error: {name}"),
        None => "agy reported a tool error".to_owned(),
    }
}

#[derive(Default)]
struct Stream {
    result: Option<Value>,
    failure: Option<&'static str>,
    tool_error: Option<String>,
}

impl Stream {
    fn push(&mut self, line: &[u8]) {
        let Ok(mut event) = serde_json::from_slice::<Value>(line) else {
            self.failure = Some("invalid agy event");
            return;
        };
        match event.get("event").and_then(Value::as_str) {
            Some("init") if self.result.is_none() => {
                if event
                    .pointer("/init/permission_mode")
                    .is_some_and(|mode| mode != "request-review")
                {
                    self.failure = Some("unexpected agy permission mode");
                }
            }
            Some("result") if self.result.is_none() => {
                self.result = Some(event.get_mut("result").map(Value::take).unwrap_or_default());
            }
            Some("step_update")
                if self.result.is_none()
                    && event.get("step_update").is_some_and(Value::is_object) =>
            {
                if let Some(info) = event.pointer("/step_update/tool_info")
                    && info.get("error").is_some_and(|e| !e.is_null())
                {
                    self.tool_error.get_or_insert_with(|| tool_error(info));
                }
            }
            _ => self.failure = Some("unexpected agy event"),
        }
    }
}

pub(super) fn read(output: &Output, shaped: bool) -> Result<AgentReply, AgentError> {
    let mut stream = Stream::default();
    for line in output.stdout.split(|b| *b == b'\n') {
        if !line.iter().all(u8::is_ascii_whitespace) {
            stream.push(line);
        }
    }
    let result = stream.result.unwrap_or_default();
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stderr = stderr.trim();
    let usage = result.get("usage").and_then(usage);
    let error = result.get("error").filter(|e| !e.is_null() && *e != "");
    if !output.status.success()
        || result.get("status").and_then(Value::as_str) != Some("SUCCESS")
        || error.is_some()
    {
        // Never feed tool output or agent prose to the login and provider classifiers.
        let error = error.and_then(Value::as_str).map(quit_diagnostics);
        return Err(AgentError::Quit {
            code: output.status.code(),
            errors: error.iter().cloned().collect(),
            stderr: quit_diagnostics(stderr),
            stdout: error.unwrap_or_default(),
            spent: Box::new(Spent {
                usage,
                cost_usd: None,
            }),
        });
    }
    let structured = result
        .get("structured_output")
        .filter(|v| v.is_object())
        .cloned();
    let text = result
        .get("response")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty());
    let failure = stream
        .tool_error
        .as_deref()
        .or_else(|| {
            stderr
                .lines()
                .any(|line| notice(line, NoticeUse::Veto))
                .then_some(APPROVAL)
        })
        .or(stream.failure)
        .or_else(|| (shaped && structured.is_none()).then_some("agy gave no structured object"))
        .or_else(|| (!shaped && text.is_none()).then_some("agy gave no response"));
    if let Some(reason) = failure {
        return Err(AgentError::NoAnswer {
            stderr: reason.to_owned(),
            stdout: String::new(),
            spent: Spent {
                usage,
                cost_usd: None,
            },
        });
    }
    Ok(AgentReply {
        structured,
        text: text.map(str::to_owned),
        usage,
        cost_usd: None,
        denials: Vec::new(),
        identity: None,
    })
}
