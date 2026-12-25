//! Only the final result counts. A headless refusal need not fail the process
//! or even its result (realm @nick/craft, node #995).

use std::ops::Range;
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
    total.checked_add(cache_read)?;
    if raw
        .get("total_tokens")
        .is_some_and(|v| v.as_u64() != Some(total))
    {
        return None;
    }
    Some(Usage {
        input,
        output,
        cache_read,
        cache_write: 0,
    })
}

const APPROVAL: &str = "Tool requires approval";

fn has_denied_actions(result: &Value) -> bool {
    result
        .get("denied_actions")
        .is_some_and(|v| !v.is_null() && v.as_array().is_none_or(|a| !a.is_empty()))
}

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

fn question_target(head: &str) -> Option<&str> {
    let prompt = head
        .rsplit(|c: char| !name_char(c) && !c.is_whitespace())
        .next()
        .unwrap_or_default();
    let mut parts = prompt.split_whitespace().rev();
    let name = parts.next()?;
    let mut verb = parts.next()?;
    if verb.eq_ignore_ascii_case("tool") {
        verb = parts.next()?;
    }
    (!name.ends_with('.')
        && matches!(
            verb.to_ascii_lowercase().as_str(),
            "allow" | "approve" | "confirm"
        ))
    .then_some(verb)
}

// Index each suffix independently so a truncated call cannot hide the next
// prompt or force a rescan (realm @nick/craft, node #1010). At either paren
// record the next unmatched ')' to its right, or EOF. An opening quote skips
// to the state after the next like quote, regardless of earlier broken quotes.
fn call_ends(message: &str) -> Vec<usize> {
    let eof = message.len();
    let mut ends = vec![eof; eof];
    let (mut next, mut single, mut double) = (eof, eof, eof);
    for (at, mark) in message.rmatch_indices(['(', ')', '\'', '"']) {
        let prefix = message.split_at(at).0;
        if prefix.bytes().rev().take_while(|&b| b == b'\\').count() % 2 == 1 {
            continue;
        }
        if let Some(slot) = ends.get_mut(at) {
            *slot = next;
        }
        match mark {
            ")" => next = at,
            "(" => next = ends.get(next).copied().unwrap_or(eof),
            "'" => std::mem::swap(&mut single, &mut next),
            "\"" => std::mem::swap(&mut double, &mut next),
            _ => {}
        }
    }
    ends
}

// Find complete prompts before splitting dotted names, clauses or lines.
// Advance past each call once, even when it isn't followed by a question.
fn approval_questions(message: &str) -> impl Iterator<Item = Range<usize>> {
    let ends = std::cell::LazyCell::new(|| call_ends(message));
    let mut rest = message;
    std::iter::from_fn(move || {
        while let Some(at) = rest.find(['(', '?']) {
            let (head, tail) = rest.split_at(at);
            rest = tail.split_at(1).1;
            let Some(verb) = question_target(head) else {
                continue;
            };
            if tail.starts_with('(') {
                let end = *ends.get(message.len() - tail.len())?;
                let Some(after) = message.get(end..)?.strip_prefix(')') else {
                    continue;
                };
                rest = after.trim_start();
                let Some(next) = rest.strip_prefix('?') else {
                    continue;
                };
                rest = next;
            }
            return Some(message.substr_range(verb)?.start..message.len() - rest.len());
        }
        None
    })
}

fn denial(word: &str) -> bool {
    matches!(
        word,
        "denied" | "denial" | "blocked" | "forbidden" | "refused" | "rejected" | "disallowed"
    )
}

fn status_code(token: &str) -> bool {
    token.split_once(['_', '-', '.']).is_some_and(|(head, _)| {
        denial(head)
            || ((permission(head) || negation(head) || matches!(head, "access" | "soft" | "not"))
                && refusal(token, true))
    })
}

// A label alone is ambiguous: "Tool" can introduce a status instead of a name.
fn tool_target(previous: &str, token: &str, tail: &str, rest: &str) -> bool {
    if !matches!(previous, "" | "tool") || permission(token) {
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
    let raw = verb.unwrap_or_default();
    let verb = raw.trim_end_matches(['.', ',', ';', ':', '!']);
    (grant(verb) || (compound && verb == "completed"))
        && (raw.ends_with(['.', ',', ';', '!']) || !next.next().is_some_and(permission))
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
            let current = if target {
                "id"
            } else if status_code(token) {
                "denied"
            } else if tool_target(previous, token, tail, rest) {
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
    text.split_inclusive(['.', '!', '?']).any(|sentence| {
        let mut subject = false;
        sentence.split([';', ',']).any(|clause| {
            subject = words(clause).any(permission) || (subject && continuation(clause));
            refusal(clause, subject)
        })
    })
}

fn without_http_prefix(line: &str) -> &str {
    let Some((prefix, rest)) = line.split_once(char::is_whitespace) else {
        return line;
    };
    let is_http = prefix.eq_ignore_ascii_case("http")
        || prefix.split_at_checked(5).is_some_and(|(head, version)| {
            head.eq_ignore_ascii_case("http/")
                && version
                    .split('.')
                    .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
        });
    if is_http { rest } else { line }
}

fn status_reason(line: &str) -> Option<&str> {
    let message = without_http_prefix(line).trim_start();
    let (code, rest) = message.split_once([' ', '\t', ':'])?;
    (code.len() == 3 && code.bytes().all(|c| c.is_ascii_digit())).then(|| rest.trim_start())
}

const ACCESS_ERRORS: &[&str] = &[
    "forbidden",
    "access denied",
    "permission denied",
    "permission_denied",
];

fn access_error(reason: &str) -> bool {
    ACCESS_ERRORS.contains(&reason)
}

fn model_name(name: &str) -> bool {
    name.split(['/', ':'])
        .all(|part| !part.is_empty() && part.chars().all(name_char))
}

fn model_unavailable(reason: &str) -> bool {
    reason
        .strip_prefix("model <")
        .and_then(|s| s.strip_suffix("> is unavailable"))
        .is_some_and(model_name)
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

fn counted_explanation(detail: &str) -> bool {
    let Some((when, rest)) = detail.split_once(' ') else {
        return false;
    };
    let Some((count, unit)) = rest.split_once(' ') else {
        return false;
    };
    matches!(when, "after" | "beyond")
        && !count.is_empty()
        && count.bytes().all(|b| b.is_ascii_digit())
        && matches!(
            unit,
            "attempts to send requests"
                | "seconds while processing requests"
                | "requests"
                | "api calls"
        )
}

fn provider_refusal(reason: &str) -> bool {
    let Some(detail) = ACCESS_ERRORS
        .iter()
        .find_map(|head| reason.strip_prefix(head))
    else {
        return false;
    };
    match detail {
        ""
        | " for this request"
        | " on all requests"
        | " while processing requests"
        | " because requests to this model require additional tokens"
        | " since the account has insufficient tokens"
        | " as requests are disabled" => true,
        _ => {
            detail
                .strip_prefix(" for model <")
                .and_then(|s| s.strip_suffix('>'))
                .is_some_and(model_name)
                || detail.strip_prefix(' ').is_some_and(counted_explanation)
        }
    }
}

// On failure only, keep standalone host diagnostics (realm @nick/craft, nodes #913, #995).
// Match the whole line: a notice can itself quote a login or balance error.
fn host_diagnostic(line: &str) -> bool {
    let line = line
        .trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
        .trim_end()
        .trim_end_matches('.');
    if invalid_selection(line) {
        return true;
    }
    let lower = line.to_ascii_lowercase();
    let status = status_reason(&lower);
    let reason = status.unwrap_or(&lower);
    if status.is_some() && (provider_refusal(reason) || model_unavailable(reason)) {
        return true;
    }
    let (head, detail) = reason.split_once(':').unwrap_or((reason, ""));
    let login = |s| {
        matches!(
            s,
            "authentication required" | "authentication failed or timed out" | "not signed in"
        )
    };
    let detail = detail.trim();
    match head.trim() {
        "request rejected" | "payment rejected" => {
            BALANCE_CODES.contains(&detail)
                || matches!(detail, "package has expired" | "plan does not yet include")
                || matches!(
                    detail.replace(['_', '-'], " ").as_str(),
                    "insufficient balance" | "insufficient balance error" | "insufficient quota"
                )
        }
        "method not allowed" => status.is_some() && detail.is_empty(),
        reason if login(reason) => access_error(detail),
        reason if login(detail) => access_error(reason),
        reason if access_error(detail) => status.is_some() && access_error(reason),
        _ => false,
    }
}

// A complete question yields one None, so neither path can read the
// arguments as diagnostics (realm @nick/craft, node #1010).
fn diagnostic_lines(message: &str) -> impl Iterator<Item = Option<&str>> {
    let mut questions = approval_questions(message).peekable();
    // CRLF is one boundary; a lone CR is another.
    let mut lines = message.lines().flat_map(|line| line.split('\r'));
    std::iter::from_fn(move || {
        let first = lines.next()?;
        let mut end = message.substr_range(first).unwrap_or_default().end;
        let mut line = Some(first);
        while let Some(span) = questions.next_if(|span| span.start < end) {
            line = None;
            while end < span.end {
                end = message.substr_range(lines.next()?).unwrap_or_default().end;
            }
        }
        Some(line)
    })
}

fn redact_notices(message: &str) -> String {
    let mut safe = String::new();
    let mut lines = diagnostic_lines(message).peekable();
    while let Some(line) = lines.next() {
        match line {
            None => safe.push_str(APPROVAL),
            Some(line) if notice(line) && !host_diagnostic(line) => {
                // Indented targets and arguments belong to this notice, even
                // when they contain words that look like a provider refusal.
                while lines
                    .next_if(|s| s.is_some_and(|s| s.starts_with([' ', '\t'])))
                    .is_some()
                {}
                safe.push_str(APPROVAL);
            }
            Some(line) => safe.push_str(line),
        }
        if lines.peek().is_some() || message.ends_with('\n') {
            safe.push('\n');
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

#[test]
fn status_reason_accepts_numeric_http_versions_and_rejects_malformed_ones() {
    assert_eq!(status_reason("HTTP/2.0 403 Forbidden"), Some("Forbidden"));
    assert_eq!(status_reason("http/1.1 403 Forbidden"), Some("Forbidden"));
    assert_eq!(status_reason("HTTP 403 Forbidden"), Some("Forbidden"));
    assert_eq!(status_reason("HTTP/1.2.3 403 Forbidden"), Some("Forbidden"));
    assert_eq!(status_reason("403: Forbidden"), Some("Forbidden"));
    for bad in [
        "HTTP/ 403 Forbidden",
        "http/ 403 Forbidden",
        "HTTP/2. 403 Forbidden",
        "HTTP/.2 403 Forbidden",
        "HTTP/2a 403 Forbidden",
        "HTTP/2.0 403",
        "foo",
    ] {
        assert_eq!(status_reason(bad), None, "{bad}");
    }
}

#[test]
fn host_diagnostic_preserves_http_2_0_and_not_signed_in() {
    for good in [
        "HTTP/2.0 403 Forbidden",
        "HTTP/2.0 403 Forbidden: Not signed in",
        "403 Forbidden: Not signed in",
        "Not signed in: access denied",
    ] {
        assert!(host_diagnostic(good), "{good}");
    }
    assert!(!host_diagnostic(
        "403 Forbidden: Not signed in private-marker"
    ));
}

#[test]
fn usage_handles_agy_1_5_32_uncached_input_thinking_and_multiturn_cache_read() {
    // Observed on agy 1.5.32: input_tokens excludes cache_read_tokens,
    // output_tokens includes thinking_tokens, total_tokens == input + output.
    let two_turn = serde_json::json!({
        "input_tokens": 16789,
        "output_tokens": 149,
        "thinking_tokens": 108,
        "cache_read_tokens": 12211,
        "total_tokens": 16938
    });
    assert_eq!(
        usage(&two_turn),
        Some(Usage {
            input: 16789,
            output: 149,
            cache_read: 12211,
            cache_write: 0,
        })
    );
    let multi_turn = serde_json::json!({
        "input_tokens": 2375,
        "output_tokens": 8,
        "thinking_tokens": 6,
        "cache_read_tokens": 12211,
        "total_tokens": 2383
    });
    assert_eq!(
        usage(&multi_turn),
        Some(Usage {
            input: 2375,
            output: 8,
            cache_read: 12211,
            cache_write: 0,
        })
    );
    let overflow = serde_json::json!({
        "input_tokens": u64::MAX - 1,
        "output_tokens": 1,
        "cache_read_tokens": 1,
        "total_tokens": u64::MAX
    });
    assert_eq!(usage(&overflow), None);
}

#[test]
fn benign_read_error_allows_only_recoverable_read_tool_errors() {
    for (name, message) in [
        ("read_file", "file does not exist"),
        ("read_file", "  File does not exist\n"),
        ("view_file", "no such file or directory"),
        ("list_dir", "directory does not exist"),
    ] {
        let info = serde_json::json!({
            "name": name,
            "error": {"type": "TOOL_ERROR", "message": message}
        });
        assert!(benign_read_error(&info), "{name}: {message}");
    }
    for info in [
        serde_json::json!({
            "name": "read_file",
            "error": {"type": "TOOL_ERROR", "message": "permission check failed for read_file: Permission denied"}
        }),
        serde_json::json!({
            "name": "read_file",
            "error": {"type": "PERMISSION_DENIED", "message": "file does not exist"}
        }),
        serde_json::json!({
            "name": "read_file",
            "error": "file does not exist"
        }),
        serde_json::json!({
            "name": "write_file",
            "error": {"type": "TOOL_ERROR", "message": "file does not exist"}
        }),
        serde_json::json!({
            "name": "run_command",
            "error": {"type": "TOOL_ERROR", "message": "file does not exist"}
        }),
        serde_json::json!({
            "error": {"type": "TOOL_ERROR", "message": "file does not exist"}
        }),
    ] {
        assert!(!benign_read_error(&info), "{info}");
    }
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
    if words(line).any(denial) {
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

fn permission_denial_message(message: &str) -> bool {
    let lower = message.to_ascii_lowercase();
    lower.contains("permission check failed")
        || lower.contains("user denied permission")
        || lower.contains("permission denied")
}

fn permission_denial_type(kind: &str) -> bool {
    let lower = kind.to_ascii_lowercase();
    lower.contains("permission") || lower.contains("denied") || lower.contains("approval")
}

fn permission_tool_error(info: &Value) -> bool {
    match info.get("error") {
        Some(Value::Object(error)) => {
            error
                .get("type")
                .and_then(Value::as_str)
                .is_some_and(permission_denial_type)
                || error
                    .get("message")
                    .and_then(Value::as_str)
                    .is_some_and(permission_denial_message)
        }
        Some(Value::String(message)) => permission_denial_message(message),
        _ => false,
    }
}

fn benign_read_message(msg: &str) -> bool {
    if msg.contains(['\n', '\r']) || permission_denial_message(msg) {
        return false;
    }
    matches!(
        msg,
        "file does not exist"
            | "directory does not exist"
            | "no such file or directory"
            | "path is a directory, not a file"
    ) || msg
        .strip_prefix("declaring permissions: failed to parse path:")
        .and_then(|rest| rest.strip_suffix("must be an absolute path: path is not absolute"))
        .is_some()
        || msg.starts_with("invalid line range: ")
        || msg.starts_with("invalid startline ")
        || msg.starts_with("invalid endline ")
        || msg.starts_with("invalid byteoffset: ")
        || msg.starts_with("invalid byteoffset ")
}

fn benign_read_error(info: &Value) -> bool {
    let Some("read_file" | "view_file" | "list_dir") = info.get("name").and_then(Value::as_str)
    else {
        return false;
    };
    let Some(error) = info.get("error").and_then(Value::as_object) else {
        return false;
    };
    let Some("TOOL_ERROR") = error.get("type").and_then(Value::as_str) else {
        return false;
    };
    let Some(message) = error.get("message").and_then(Value::as_str) else {
        return false;
    };
    benign_read_message(&message.trim().to_ascii_lowercase())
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
    permission_denied: bool,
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
                self.result = Some(event.get_mut("result").map_or_default(Value::take));
            }
            Some("step_update")
                if self.result.is_none()
                    && event.get("step_update").is_some_and(Value::is_object) =>
            {
                if let Some(info) = event.pointer("/step_update/tool_info")
                    && info.get("error").is_some_and(|e| !e.is_null())
                {
                    if permission_tool_error(info) {
                        self.permission_denied = true;
                    } else if !benign_read_error(info) {
                        self.tool_error.get_or_insert_with(|| tool_error(info));
                    }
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
            marks: Vec::new(),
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
    let approval = stream.permission_denied
        || has_denied_actions(&result)
        || diagnostic_lines(&stderr).any(|line| line.is_none_or(notice));
    let failure = approval
        .then_some(APPROVAL)
        .or(stream.tool_error.as_deref())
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

#[cfg(test)]
#[path = "reply_tests.rs"]
mod tests;
