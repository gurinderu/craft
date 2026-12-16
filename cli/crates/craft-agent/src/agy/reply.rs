//! Only the final result counts. A headless refusal need not fail the process
//! or even its result (realm @nick/craft, node #995).

use std::process::Output;

use serde_json::Value;

use super::page::diagnostics;
use crate::opencode::stream::BALANCE_CODES;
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

fn grant(word: &str) -> bool {
    matches!(
        word,
        "allowed" | "permitted" | "approved" | "granted" | "authorized"
    )
}

fn negation(word: &str) -> bool {
    matches!(word, "never" | "cannot" | "isn" | "wasn" | "must")
}

fn question_target(head: &str) -> bool {
    let prompt = head
        .rsplit(|c: char| !name_char(c) && !c.is_whitespace())
        .next()
        .unwrap_or_default();
    let mut parts = prompt.split_whitespace().rev();
    let Some(name) = parts.next() else {
        return false;
    };
    let verb = match parts.next() {
        Some("tool") => parts.next(),
        other => other,
    };
    matches!(verb, Some("allow" | "approve" | "confirm"))
        && !name.ends_with('.')
        && name.chars().all(name_char)
}

// Read the whole question before sentence or clause punctuation can split
// a dotted target or its arguments. Each parenthesis is visited once.
fn approval_question(line: &str) -> bool {
    let mut depth = 0;
    let mut parts = line.split_inclusive(['(', ')', '?']).peekable();
    while let Some(part) = parts.next() {
        if part.strip_suffix('?').is_some_and(question_target) {
            return true;
        }
        if let Some(head) = part.strip_suffix('(') {
            if depth > 0 || question_target(head) {
                depth += 1;
            }
        } else if depth > 0 && part.ends_with(')') {
            depth -= 1;
            if depth == 0
                && parts
                    .peek()
                    .is_some_and(|s| s.trim_start().starts_with('?'))
            {
                return true;
            }
        }
    }
    false
}

fn status_code(token: &str) -> bool {
    token.split_once(['_', '-']).is_some_and(|(head, _)| {
        (permission(head) || negation(head) || matches!(head, "access" | "soft" | "not"))
            && refusal(token, true)
    })
}

// A label alone is ambiguous: "Tool" can introduce a status instead of a name.
fn tool_target(previous: &str, token: &str, tail: &str, rest: &str) -> bool {
    if !matches!(previous, "" | "tool") || permission(token) || status_code(token) {
        return false;
    }
    let compound = token.contains(['_', '-', '.']);
    let mut next = rest.split_whitespace();
    if tail == ":" {
        return compound && next.next().is_some_and(permission);
    }
    if previous != "tool" || !tail.trim().is_empty() || token == "not" || negation(token) {
        return false;
    }
    let verb = match next.next() {
        Some("is" | "was") => next.next(),
        first => first,
    };
    let verb = verb
        .unwrap_or_default()
        .trim_end_matches(['.', ',', ';', ':', '!']);
    (grant(verb) || (compound && verb == "completed")) && !next.next().is_some_and(permission)
}

// Keep target identifiers out of both the word scan and the sentence splitter.
fn notice_text(line: &str) -> String {
    let lower = line.to_ascii_lowercase();
    let mut text = String::with_capacity(line.len());
    let mut rest = lower.as_str();
    let mut previous = "";
    let mut subject = false;
    let mut target = false;
    for part in lower.split_inclusive(|c| !name_char(c)) {
        rest = rest.strip_prefix(part).unwrap_or_default();
        let token = part.trim_end_matches(|c| !name_char(c) || c == '.');
        let tail = part.strip_prefix(token).unwrap_or_default();
        if !token.is_empty() {
            let current = if target || tool_target(previous, token, tail, rest) {
                "id"
            } else if token == "request-review" {
                "mode"
            } else {
                token
            };
            subject |= permission(current);
            target = current == "for"
                && subject
                && (permission(previous)
                    || previous == "request"
                    || grant(previous)
                    || requirement(previous));
            previous = current;
            text.push_str(previous);
        }
        text.push_str(tail);
        if tail.contains(['.', ';', ',', '!', '?', ':']) {
            previous = "";
            subject = false;
            target = false;
        }
    }
    text
}

fn notice(line: &str) -> bool {
    let text = notice_text(line);
    approval_question(&text)
        || text.split_inclusive(['.', '!', '?']).any(|sentence| {
            let mut subject = false;
            sentence.split([';', ',']).any(|clause| {
                subject = words(clause).any(permission) || (subject && continuation(clause));
                refusal(clause, subject)
            })
        })
}

fn status_reason(line: &str) -> Option<&str> {
    let message = match line.split_once(char::is_whitespace) {
        Some(("http" | "http/1.0" | "http/1.1" | "http/2" | "http/3", rest)) => rest.trim_start(),
        _ => line,
    };
    let (code, rest) = message.split_once([' ', '\t', ':'])?;
    (code.len() == 3 && code.bytes().all(|c| c.is_ascii_digit())).then(|| rest.trim_start())
}

fn access_error(reason: &str) -> bool {
    matches!(
        reason,
        "forbidden" | "access denied" | "permission denied" | "permission_denied"
    )
}

fn model_name(name: &str) -> bool {
    name.split('/')
        .all(|part| !part.is_empty() && part.chars().all(name_char))
}

fn invalid_selection(line: &str) -> bool {
    let Some((name, echoed)) = line
        .strip_prefix("invalid model selection (--model \"")
        .and_then(|s| {
            s.strip_suffix(" is not recognized as a known model or custom model in settings")
        })
        .and_then(|s| s.split_once("\" --effort \"\"): model "))
    else {
        return false;
    };
    name == echoed && model_name(name)
}

fn provider_refusal(reason: &str) -> bool {
    if let Some(head) = reason
        .strip_suffix(" on all requests")
        .or_else(|| reason.strip_suffix(" while processing requests"))
    {
        return access_error(head);
    }
    let (head, target) = reason.split_once(" for ").unwrap_or((reason, ""));
    access_error(head)
        && (matches!(target, "" | "this request")
            || target
                .strip_prefix("model <")
                .and_then(|s| s.strip_suffix('>'))
                .is_some_and(model_name))
}

// On failure only, keep standalone host diagnostics (realm @nick/craft, nodes #913, #995).
// Match the whole line: a notice can itself quote a login or balance error.
fn host_diagnostic(line: &str) -> bool {
    let line = line.trim().trim_end_matches('.');
    if invalid_selection(line) {
        return true;
    }
    let lower = line.to_ascii_lowercase();
    let status = status_reason(&lower);
    let reason = status.unwrap_or(&lower);
    let (head, detail) = reason.split_once(':').unwrap_or((reason, ""));
    let login = |s| {
        matches!(
            s,
            "authentication required" | "authentication failed or timed out"
        )
    };
    let detail = detail.trim();
    match head.trim() {
        "request rejected" | "payment rejected" => {
            BALANCE_CODES.contains(&detail)
                || matches!(
                    detail.replace(['_', '-'], " ").as_str(),
                    "insufficient balance" | "insufficient balance error" | "insufficient quota"
                )
        }
        "method not allowed" => status.is_some() && detail.is_empty(),
        reason if login(reason) => access_error(detail),
        reason if login(detail) => access_error(reason),
        reason if access_error(detail) => status.is_some() && access_error(reason),
        reason => status.is_some() && detail.is_empty() && provider_refusal(reason),
    }
}

fn redact_notices(message: &str) -> String {
    let mut safe = String::new();
    for line in message.split_inclusive('\n') {
        if notice(line) && !host_diagnostic(line) {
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

fn refusal(line: &str, subject: bool) -> bool {
    let has = |set: &[&str]| words(line).any(|w| set.contains(&w));
    if has(&["allow", "approve", "confirm"]) && (line.contains('?') || has(&["please", "to"])) {
        return true;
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
    let mut negated = words(line).any(negation);
    let granted = words(line).any(|w| w == "allow" || grant(w));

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
    (negated && granted) || (subject && pending)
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
    let stderr = diagnostics(stderr.trim());
    let usage = result.get("usage").and_then(usage);
    let error = result.get("error").filter(|e| !e.is_null() && *e != "");
    if !output.status.success()
        || result.get("status").and_then(Value::as_str) != Some("SUCCESS")
        || error.is_some()
    {
        // Never feed tool output or agent prose to the login and provider classifiers.
        let error = error
            .and_then(Value::as_str)
            .map(|s| redact_notices(&diagnostics(s)));
        return Err(AgentError::Quit {
            code: output.status.code(),
            errors: error.iter().cloned().collect(),
            stderr: redact_notices(&stderr),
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
        .or_else(|| stderr.lines().any(notice).then_some(APPROVAL))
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
