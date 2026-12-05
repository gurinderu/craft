//! A provider's refusal for its request rate in what a task's host said (realm @nick/craft, node
//! #889): a 429, "too many requests", a rate limit by any spelling — and the wait it asked for,
//! when it named one. The runner asks such a task again and slows its model's lane
//! (`craft_agent::pace`), spending no attempt. The account's usage limit, the sustained rate limit
//! known by its words (`limit.rs`, node #715) and a missing login are not this: they stop the run,
//! and are read first.

mod hint;

use std::sync::LazyLock;

use craft_agent::opencode::stream::STATUS_429;
use craft_agent::pace::Refusal;
use craft_agent::{AgentError, AgentReply};
use craft_review::plain;
use regex::Regex;

use super::HostKind;
use super::host::Host;
use super::limit::usage_limit_text;

pub(crate) use hint::retry_hint;

fn compiled(patterns: &[&str]) -> Vec<Regex> {
    patterns.iter().filter_map(|p| Regex::new(p).ok()).collect()
}

static RATE: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    // opencode's mark of the host's own 429 (`craft_agent::opencode::stream::STATUS_429`), read as
    // its writer writes it, so the two cannot drift apart (realm @nick/craft, node #889).
    let marked = format!(r"\({}[;)]", regex::escape(STATUS_429));
    let mut rate = compiled(&[
        r"(?i)\btoo many requests\b",
        // `rate limit`, `rate-limited`, `rate_limit_error`, `RateLimitError`.
        r"(?i)\brate[ _-]?limit",
        r"(?i)\b(?:status|code|http|error)\b\W{0,3}429\b",
        r#"(?i)"?status_?(?:code)?"?\s*[:=]\s*429\b"#,
        r"(?i)\b429\b\W{0,3}too many",
    ]);
    rate.extend(Regex::new(&marked).ok());
    rate
});

/// The line of `text` that says a refusal for the request rate, plain as it reaches a terminal
/// ([`plain`]) and cut to 200 characters; `None` when no line does.
pub(crate) fn rate_text(text: &str) -> Option<String> {
    text.split(['\n', '\r'])
        .map(plain::line)
        .find(|l| RATE.iter().any(|re| re.is_match(l)))
        .map(|l| l.chars().take(200).collect())
}

/// Codex's own words for a provider's refusal for its request rate, as codex-cli 0.172.0 writes
/// them on stderr: `ERROR: ` and its turn error — the retries spent, `exceeded retry limit, last
/// status: 429 Too Many Requests[, request id: …]` (observed against a stand-in server); a status
/// it did not retry, `unexpected status 429 …` (its `UnexpectedResponseError`); or the provider's
/// refusal in the stream, `rate limit exceeded: <the provider's message>` (its `RateLimitExceeded`,
/// for the `rate_limit_exceeded` and `slow_down` codes), whose message may say "try again in
/// 11.054s" — an older Codex putting a `[<time>]` before them. Only these shapes: any other
/// `ERROR:` line may be a repository's own text in a command's output.
static CODEX_ERROR: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(
        r"^(?:\[[^\]]*\]\s*)?ERROR: (?:exceeded retry limit, last status: 429\b|unexpected status 429\b|rate limit exceeded: )",
    )
    .ok()
});

/// Codex's own rate errors in its stderr, where the rest is its progress: the agent's commands,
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
/// error events; Codex's own rate errors; pi's error — its failed final message, or on a failed
/// exit what it printed with no event (no turn ran), never the agent's final text, which its
/// backend falls back to beside it — and its stderr; a delegated task's runtime error.
fn host_words(host: &Host, outcome: &Result<AgentReply, AgentError>) -> Option<String> {
    let Err(e) = outcome else { return None };
    match (host.kind, e) {
        (_, AgentError::Failed { subtype }) => super::outcome::runtime_words(subtype),
        (HostKind::OpenCode, AgentError::Quit { errors, .. }) => Some(errors.join("\n")),
        (
            HostKind::Codex,
            AgentError::Quit { stderr, .. } | AgentError::NoAnswer { stderr, .. },
        ) => Some(codex_errors(stderr)),
        (HostKind::Pi, AgentError::Quit { stderr, errors, .. }) => {
            Some(format!("{}\n{stderr}", errors.join("\n")))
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
