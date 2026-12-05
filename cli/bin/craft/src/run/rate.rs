//! A provider's refusal for its request rate in what a task's host said (realm @nick/craft, node
//! #889): a 429, "too many requests", a rate limit by any spelling — and the wait it asked for,
//! when it named one. The runner asks such a task again and slows its model's lane
//! (`craft_agent::pace`), spending no attempt. The account's usage limit, the sustained rate limit
//! known by its words (`limit.rs`, node #715) and a missing login are not this: they stop the run,
//! and are read first.

use std::sync::LazyLock;
use std::time::Duration;

use craft_agent::pace::Refusal;
use craft_agent::{AgentError, AgentReply};
use craft_review::plain;
use regex::Regex;

use super::host::Host;
use super::limit::usage_limit_text;

/// How long an answer's text may be and still be read as a refusal rather than an answer.
const SHORT_REPLY: usize = 300;

fn compiled(patterns: &[&str]) -> Vec<Regex> {
    patterns.iter().filter_map(|p| Regex::new(p).ok()).collect()
}

static RATE: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    compiled(&[
        r"(?i)\btoo many requests\b",
        // `rate limit`, `rate-limited`, `rate_limit_error`, `RateLimitError`.
        r"(?i)\brate[ _-]?limit",
        r"(?i)\b(?:status|code|http|error)\b\W{0,3}429\b",
        r#"(?i)"?status_?(?:code)?"?\s*[:=]\s*429\b"#,
        r"(?i)\b429\b\W{0,3}too many",
    ])
});

/// A number of milliseconds, then one with its unit (seconds when it names none).
static HINT_MS: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"(?i)\bretry[-_ ]?after[-_ ]?ms\W{0,3}(\d+(?:\.\d+)?)").ok());
static HINTS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    compiled(&[
        r"(?i)\bretry[-_ ]?after\W{0,3}(\d+(?:\.\d+)?)\s*(ms|milliseconds?|s|secs?|seconds?|m|mins?|minutes?)?\b",
        r"(?i)\b(?:try again|retry) in (\d+(?:\.\d+)?)\s*(ms|milliseconds?|s|secs?|seconds?|m|mins?|minutes?)\b",
    ])
});

/// How many seconds one of `unit` is.
fn seconds_in(unit: &str) -> f64 {
    match unit.to_ascii_lowercase().as_str() {
        "ms" | "millisecond" | "milliseconds" => 0.001,
        "m" | "min" | "mins" | "minute" | "minutes" => 60.0,
        _ => 1.0,
    }
}

/// The wait `text` asks for: a `Retry-After` (`retry_after`, `retry-after-ms`) or a "try again in
/// N s"; `None` when it names none. The pace caps it (`craft_agent::pace::HINT_CAP`).
pub(crate) fn retry_hint(text: &str) -> Option<Duration> {
    let number = |s: &str| s.parse::<f64>().ok();
    if let Some(ms) = HINT_MS
        .as_ref()
        .and_then(|re| re.captures(text))
        .and_then(|c| number(c.get(1)?.as_str()))
    {
        return Duration::try_from_secs_f64(ms / 1000.0).ok();
    }
    HINTS.iter().find_map(|re| {
        let c = re.captures(text)?;
        let n = number(c.get(1)?.as_str())?;
        let unit = c.get(2).map_or(1.0, |u| seconds_in(u.as_str()));
        Duration::try_from_secs_f64(n * unit).ok()
    })
}

/// The line of `text` that says a refusal for the request rate, plain as it reaches a terminal
/// ([`plain`]) and cut to 200 characters; `None` when no line does.
pub(crate) fn rate_text(text: &str) -> Option<String> {
    text.split(['\n', '\r'])
        .map(plain::line)
        .find(|l| RATE.iter().any(|re| re.is_match(l)))
        .map(|l| l.chars().take(200).collect())
}

/// What a task's outcome said where a refusal would be: a failed exit's streams and error events,
/// a clean exit's stderr (its stdout may be the agent's own prose), a delegated turn's failure,
/// and a short reply that is no answer at all.
fn said(outcome: &Result<AgentReply, AgentError>) -> Option<String> {
    match outcome {
        Ok(r) if r.structured.is_none() => r
            .text
            .as_deref()
            .map(str::trim)
            .filter(|t| t.chars().count() <= SHORT_REPLY && !t.contains('{'))
            .map(str::to_owned),
        Err(AgentError::Quit {
            stderr,
            stdout,
            errors,
            ..
        }) => Some(format!("{}\n{stderr}\n{stdout}", errors.join("\n"))),
        Err(AgentError::Exit { stderr, .. } | AgentError::NoAnswer { stderr, .. }) => {
            Some(stderr.clone())
        }
        Err(AgentError::Failed { subtype }) => Some(subtype.clone()),
        Ok(_)
        | Err(
            AgentError::Spawn { .. }
            | AgentError::Io(_)
            | AgentError::TimedOut(_)
            | AgentError::Unreadable(_)
            | AgentError::NotAnObject
            | AgentError::NoStructuredOutput
            | AgentError::NotYet { .. }
            | AgentError::HostGone(_)
            | AgentError::RateRefused(_)
            | AgentError::NotStarted,
        ) => None,
    }
}

/// The refusal for the request rate `outcome` is, on `host`; `None` for an answer, any other
/// failure, and one that says the usage limit or a missing login, which stop the run instead.
pub(crate) fn refusal_of(host: &Host, outcome: &Result<AgentReply, AgentError>) -> Option<Refusal> {
    let text = said(outcome)?;
    if usage_limit_text(&text).is_some() || host.not_logged_in(&text).is_some() {
        return None;
    }
    Some(Refusal {
        said: rate_text(&text)?,
        hint: retry_hint(&text),
    })
}

#[cfg(test)]
#[path = "rate_tests.rs"]
mod tests;
