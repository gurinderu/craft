//! A provider's refusal for its request rate in what a task's host said (realm @nick/craft, node
//! #889): a 429, "too many requests", a rate limit by any spelling — and the wait it asked for,
//! when it named one. The runner slows its model's lane and asks such a task again, no attempt
//! spent, while it has free asks left (`craft_agent::pace`). The account's usage limit, the sustained rate limit
//! known by its words (`limit.rs`, node #715), a missing login and a refusal for the account's
//! balance or quota (`provider.rs`, node #639) are not this: they stop the run, and are read first.

mod hint;

use std::borrow::Cow;
use std::sync::LazyLock;

use craft_agent::pace::Refusal;
use craft_agent::{AgentError, AgentReply};
use craft_review::plain;
use regex::Regex;

use super::HostKind;
use super::host::Host;
use super::limit::usage_limit_text;
use super::provider::{balance_text, channels, child_is_page, page, status_line, usage_cap_text};

pub(crate) use hint::retry_hint;

pub(super) fn compiled(patterns: &[&str]) -> Vec<Regex> {
    patterns.iter().filter_map(|p| Regex::new(p).ok()).collect()
}

/// A refusal for the request rate as words say it. opencode's mark of the host's own 429
/// (`craft_agent::opencode::stream::STATUS_429`) is read by the `status … 429` pattern, which its
/// tests hold to the mark as opencode's reader writes it (realm @nick/craft, node #889).
static RATE: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    compiled(&[
        r"(?i)\btoo many requests\b",
        // `rate limit`, `rate-limited`, `rate_limit_error`, `RateLimitError`.
        r"(?i)\brate[ _-]?limit",
        r"(?i)\b(?:status|code|http|error)\b\W{0,3}429\b",
        r#"(?i)"?status_?(?:code)?"?\s*[:=]\s*429\b"#,
        r"(?i)\b429\b\W{0,3}too many",
        // opencode's quota type with no balance sign beside it, which `provider.rs` reads first: a
        // free tier's per-minute quota, typed so by opencode 2.4.3 (realm @nick/craft, node #639).
        r"\bprovider\.quota\b",
    ])
});

/// Match only the provider's words, but report the original plain line, cut to 200 characters.
pub(super) fn provider_line(kind: HostKind, text: &str, patterns: &[Regex]) -> Option<String> {
    text.split(['\n', '\r'])
        .map(plain::line)
        .find(|line| {
            let words = provider_words(kind, line);
            patterns.iter().any(|re| re.is_match(&words))
        })
        .map(|l| l.chars().take(200).collect())
}

/// Codex's own words for a provider's refusal, as codex-cli 0.172.0 writes them on stderr: `ERROR: `
/// and its turn error — the retries spent, `exceeded retry limit, last status: 429 Too Many
/// Requests[, request id: …]` (observed against a stand-in server); a status it did not retry or
/// gave up on, `unexpected status <code> …` (its `UnexpectedResponseError`: `unexpected status 402
/// Payment Required: Insufficient Balance, url: …` observed against a stand-in server); the
/// provider's refusal in the stream, `rate limit exceeded: <the provider's message>` (its
/// `RateLimitExceeded`, for the `rate_limit_exceeded` and `slow_down` codes), whose message may say
/// "try again in 11.054s"; or its `QuotaExceeded` for an `insufficient_quota` code, `Quota
/// exceeded. Check your plan and billing details.` (observed; realm @nick/craft, node #639); or its
/// line for a provider's 500 after its reconnects, `We’re currently experiencing high demand, which
/// may cause temporary errors.` (observed against a stand-in server) — an older Codex putting a
/// `[<time>]` before them. Only these shapes: any other `ERROR:` line may be a repository's own
/// text in a command's output, which is read neither for a refusal nor as the error a task's
/// failure names (`provider.rs`).
static CODEX_ERROR: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(
        r"^(?:\[[^\]]*\]\s*)?ERROR: (?:exceeded retry limit, last status: \d{3}\b|unexpected status \d{3}\b|rate limit exceeded: |Quota exceeded\. |We’re currently experiencing high demand\b)",
    )
    .ok()
});

/// Codex's own line for a provider's HTTP status: `unexpected status <n>` or `last status: <n>`.
static CODEX_STATUS: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(
        r"^(?:\[[^\]]*\]\s*)?ERROR: (?:unexpected status|exceeded retry limit, last status:) (\d{3})\b",
    )
    .ok()
});

/// The HTTP status on one of Codex's own provider error lines ([`CODEX_STATUS`]).
pub(super) fn codex_status(line: &str) -> Option<u16> {
    CODEX_STATUS
        .as_ref()?
        .captures(line)?
        .get(1)
        .and_then(|m| m.as_str().parse::<u16>().ok())
}

/// Whether `line` is one of Codex's own error lines ([`CODEX_ERROR`]).
pub(super) fn codex_own(line: &str) -> bool {
    CODEX_ERROR.as_ref().is_some_and(|re| re.is_match(line))
}

/// Each of Codex's own provider error lines on `stderr` paired with whether that line or any
/// non-`codex_own` continuation line before the next `codex_own` line carries an HTML proxy page
/// (realm @nick/craft, node #1001).
pub(super) fn codex_own_lines(stderr: &str) -> Vec<(String, bool)> {
    let mut entries: Vec<(String, bool)> = Vec::new();
    for line in plain::lines(stderr) {
        if codex_own(&line) {
            let is_page = page(&line);
            entries.push((line, is_page));
        } else if let Some((_, is_page)) = entries.last_mut()
            && !*is_page
            && page(&line)
        {
            *is_page = true;
        }
    }
    entries
}

/// Codex's own provider errors in its stderr, where the rest is its progress: the agent's
/// commands, their output and its prose, which quote the repository. Proxy HTML pages — single-
/// or multi-line — are excluded.
fn codex_errors(stderr: &str) -> String {
    codex_own_lines(stderr)
        .into_iter()
        .filter_map(|(line, is_page)| (!is_page).then_some(line))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Antigravity's own refusal before it contacts the provider (realm @nick/craft, node #994).
pub(super) const AGY_SELECTION: &str = "invalid model selection (";

/// An agy model name can itself spell a provider code (realm @nick/craft, node #1010).
fn provider_words(kind: HostKind, text: &str) -> Cow<'_, str> {
    static MODEL: LazyLock<Option<Regex>> = LazyLock::new(|| {
        let name = r"[a-zA-Z0-9_.-]+(?:[:/][a-zA-Z0-9_.-]+)*";
        let selection = regex::escape(AGY_SELECTION);
        Regex::new(&format!(
            r#"(^|[\s:])(?i:model) <{name}>|{selection}--model "{name}" --effort ""\): model {name} is not recognized"#
        ))
        .ok()
    });
    if kind != HostKind::Agy {
        return Cow::Borrowed(text);
    }
    MODEL.as_ref().map_or(Cow::Borrowed(text), |re| {
        re.replace_all(text, "${1}model <id>")
    })
}

/// What the host itself said of a failed task, where a refusal is read — never the agent's prose
/// or a tool's output, which quote the repository and can say "rate limit" of its code: opencode's
/// error events; Codex's own rate errors; pi's error — its failed final message, or on a failed
/// exit what it printed with no event (no turn ran), never the agent's final text, which its
/// backend falls back to beside it — and its stderr; agy's result.error and stderr;
/// a delegated task's runtime error.
pub(super) fn host_words(host: &Host, e: &AgentError) -> Option<String> {
    match (host.kind, e) {
        (_, AgentError::Failed { subtype }) => {
            (!child_is_page(subtype)).then(|| super::outcome::runtime_words(subtype))?
        }
        (HostKind::OpenCode, AgentError::Quit { errors, marks, .. }) => {
            let lines: Vec<&str> = errors
                .iter()
                .enumerate()
                .filter(|(i, err)| !marks.get(*i).is_some_and(|m| m.page) && !page(err))
                .map(|(_, err)| err.as_str())
                .collect();
            (!lines.is_empty()).then(|| lines.join("\n"))
        }
        (
            HostKind::Codex,
            AgentError::Quit { stderr, .. } | AgentError::NoAnswer { stderr, .. },
        ) => Some(codex_errors(stderr)),
        (HostKind::Pi | HostKind::Agy, _) => {
            Some(channels(host.kind, e)?.collect::<Vec<_>>().join("\n"))
        }
        _ => None,
    }
}

/// For agy stdout is a copy of the failure or the agent's own text.
/// Only errors and stderr speak for the host (realm @nick/craft, node #1010).
pub(super) fn quit_text(kind: HostKind, stderr: &str, stdout: &str, errors: &[String]) -> String {
    if kind == HostKind::Agy {
        format!("{}\n{stderr}", errors.join("\n"))
    } else {
        format!("{stderr}\n{stdout}")
    }
}

/// All a failed task said, as the stop on the usage limit or a missing login reads it
/// (`outcome::stops`): a failure that says either is never a refusal, or the stop would be lost.
pub(super) fn whole(host: &Host, e: &AgentError) -> String {
    if let AgentError::Quit {
        stderr,
        stdout,
        errors,
        ..
    } = e
    {
        if host.kind == HostKind::Agy {
            return quit_text(host.kind, stderr, stdout, errors);
        }
        format!("{}\n{stderr}\n{stdout}", errors.join("\n"))
    } else if let AgentError::Failed { subtype } = e {
        subtype.clone()
    } else {
        String::new()
    }
}

/// The refusal for the request rate `outcome` is, on `host`, read from the host's own words
/// ([`host_words`]); `None` for an answer, any other failure, and one that says the usage limit,
/// a missing login or a refusal for the account's balance or quota — a 429 for an exhausted quota
/// among them —, which stop the run instead.
pub(crate) fn refusal_of(host: &Host, outcome: &Result<AgentReply, AgentError>) -> Option<Refusal> {
    let Err(e) = outcome else { return None };
    let words = host_words(host, e)?;
    let all = whole(host, e);
    if usage_limit_text(&all).is_some()
        || host.not_logged_in(&all).is_some()
        || balance_text(host, e, &words).is_some()
        || usage_cap_text(host.kind, &words).is_some()
    {
        return None;
    }
    Some(Refusal {
        said: status_line(host, e, |s| s == 429)
            .or_else(|| provider_line(host.kind, &words, &RATE))?,
        hint: retry_hint(&provider_words(host.kind, &words)),
    })
}

#[cfg(test)]
#[path = "rate_tests.rs"]
mod tests;
