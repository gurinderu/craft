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

fn has_notice(stderr: &str) -> bool {
    stderr.lines().any(|line| {
        line.to_ascii_lowercase()
            .replace("request-review", "mode")
            .split([';', ',', '.'])
            .any(refusal)
    })
}

fn permission(word: &str) -> bool {
    matches!(
        word,
        "permission" | "permissions" | "approval" | "confirmation" | "consent"
    )
}

fn predicate<'a>(words: &mut impl Iterator<Item = &'a str>) -> Option<&'a str> {
    match words.next() {
        Some("is" | "was" | "are" | "were") => words.next(),
        word => word,
    }
}

fn resolved_request<'a>(mut rest: impl Iterator<Item = &'a str>) -> bool {
    match predicate(&mut rest) {
        Some("granted" | "approved") => true,
        Some("not") => matches!(rest.next(), Some("required" | "needed")),
        _ => false,
    }
}

fn refusal(line: &str) -> bool {
    let mut words = line
        .split(|c: char| !c.is_ascii_alphabetic())
        .filter(|w| !w.is_empty());
    let has = |set: &[&str]| words.clone().any(|w| set.contains(&w));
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
    if has(&["allow", "approve", "confirm"]) && (line.contains('?') || has(&["please", "to"])) {
        return true;
    }
    let mentions_permission = words.clone().any(permission);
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
    while let Some(word) = words.next() {
        let mut rest = words.clone();
        match word {
            "no" if rest.next().is_some_and(permission) => {
                if !matches!(predicate(&mut rest), Some("required" | "needed")) {
                    return true;
                }
                words = rest;
            }
            "not" if matches!(rest.next(), Some("required" | "needed")) => words = rest,
            "not" => negated = true,
            "request" if resolved_request(rest) => {}
            "ask" | "asking" | "needs" | "needed" | "requires" | "required" | "request"
            | "requested" | "requesting" | "awaiting" | "pending" | "waiting" => pending = true,
            _ => {}
        }
    }
    (negated && grant) || (mentions_permission && pending)
}

fn tool_error(info: &Value) -> String {
    let name = info.get("name").and_then(Value::as_str).filter(|s| {
        (1..=64).contains(&s.len())
            && s.bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'.'))
    });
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
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
    let usage = result.get("usage").and_then(usage);
    let error = result.get("error").filter(|e| !e.is_null() && *e != "");
    if !output.status.success()
        || result.get("status").and_then(Value::as_str) != Some("SUCCESS")
        || error.is_some()
    {
        // Never feed tool output or agent prose to the login and provider classifiers.
        let error = error.and_then(Value::as_str);
        return Err(AgentError::Quit {
            code: output.status.code(),
            errors: error.into_iter().map(str::to_owned).collect(),
            stderr,
            stdout: error.unwrap_or_default().to_owned(),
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
        .or_else(|| has_notice(&stderr).then_some("Tool requires approval"))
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
