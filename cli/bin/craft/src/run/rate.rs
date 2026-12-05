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

use super::HostKind;
use super::host::Host;
use super::limit::usage_limit_text;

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

/// A line Codex writes of its own on stderr for an error, as codex-cli 0.172.0 wrote a provider's
/// 429 against a stand-in server: `ERROR: exceeded retry limit, last status: 429 Too Many
/// Requests`, `ERROR: Reconnecting... 1/1`; an older Codex put a `[<time>]` before it.
static CODEX_ERROR: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"^(?:\[[^\]]*\]\s*)?ERROR:\s").ok());

/// Codex's own error lines in its stderr, where the rest is its progress: the agent's commands,
/// their output and its prose, which quote the repository.
fn codex_errors(stderr: &str) -> String {
    let re = CODEX_ERROR.as_ref();
    plain::lines(stderr)
        .filter(|l| re.is_some_and(|re| re.is_match(l)))
        .collect::<Vec<_>>()
        .join("\n")
}

/// What the host itself said of a failed task, where a refusal is read — never the agent's prose
/// or a tool's output, which quote the repository and can say "rate limit" of its code: opencode's
/// error events; Codex's own error lines; pi's own words (its backend keeps them alone) and
/// stderr; a delegated task's runtime error.
fn host_words(host: &Host, outcome: &Result<AgentReply, AgentError>) -> Option<String> {
    let Err(e) = outcome else { return None };
    match (host.kind, e) {
        (_, AgentError::Failed { subtype }) => super::outcome::runtime_words(subtype),
        (HostKind::OpenCode, AgentError::Quit { errors, .. }) => Some(errors.join("\n")),
        (
            HostKind::Codex,
            AgentError::Quit { stderr, .. } | AgentError::NoAnswer { stderr, .. },
        ) => Some(codex_errors(stderr)),
        (HostKind::Pi, AgentError::Quit { stderr, stdout, .. }) => {
            Some(format!("{stderr}\n{stdout}"))
        }
        (HostKind::Pi, AgentError::NoAnswer { stderr, .. }) => Some(stderr.clone()),
        _ => None,
    }
}

/// All a failed task said, as the stop on the usage limit or a missing login reads it
/// (`outcome::stops`): a failure that says either is never a refusal, or the stop would be lost.
fn whole(outcome: &Result<AgentReply, AgentError>) -> String {
    match outcome {
        Err(AgentError::Quit {
            stderr,
            stdout,
            errors,
            ..
        }) => format!("{}\n{stderr}\n{stdout}", errors.join("\n")),
        Err(AgentError::NoAnswer { stderr, stdout }) => format!("{stderr}\n{stdout}"),
        Err(AgentError::Failed { subtype }) => subtype.clone(),
        _ => String::new(),
    }
}

/// The refusal for the request rate `outcome` is, on `host`, read from the host's own words
/// ([`host_words`]); `None` for an answer, any other failure, and one that says the usage limit
/// or a missing login, which stop the run instead.
pub(crate) fn refusal_of(host: &Host, outcome: &Result<AgentReply, AgentError>) -> Option<Refusal> {
    let words = host_words(host, outcome)?;
    let all = whole(outcome);
    if usage_limit_text(&all).is_some() || host.not_logged_in(&all).is_some() {
        return None;
    }
    Some(Refusal {
        said: rate_text(&words)?,
        hint: retry_hint(&words),
    })
}

#[cfg(test)]
#[path = "rate_tests.rs"]
mod tests;
