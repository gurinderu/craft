//! A provider's error in what a task's host itself said (realm @nick/craft, node #639) — never the
//! agent's prose or a tool's output, which quote the repository: read from the same host words
//! as a refusal for the request rate (`rate.rs`). A refusal for the account's balance or quota —
//! a 402, "Insufficient Balance", `insufficient_quota`, a credit balance too low — fails every
//! later task the same way until the account is paid, so it stops the run as the usage limit does,
//! resumable; any other error the host reported for a task that gave no answer is named in its
//! failure rather than only that no answer came back.

use std::sync::LazyLock;

use craft_agent::AgentError;
use craft_review::plain;
use regex::Regex;

use super::HostKind;
use super::host::Host;
use super::limit::usage_limit_text;
use super::outcome::{one_line, runtime_words};
use super::rate::{codex_own, compiled, host_words, whole};

/// How the stop names its cause, before the host's line.
pub(crate) const BALANCE: &str = "the provider refused for its account's balance or quota: ";

/// A refusal for the account's balance or quota as the hosts word it — only by a sign that names
/// the account's balance: a 402 itself, by its status (opencode's mark of it,
/// `craft_agent::opencode::stream::STATUS_402`; Codex's `unexpected status 402 Payment Required`
/// or `last status: 402`; pi's or agy's status line), a balance code (deepseek's
/// `insufficient_balance_error`, openai's `insufficient_quota` — in pi's body, or opencode's mark of
/// it from its body, `craft_agent::opencode::stream::BALANCE_CODES`, an account cap among them, or a
/// delegated child's error as the opencode plugin marks it), deepseek's words
/// "Insufficient Balance", and Codex's own `ERROR: Quota exceeded.`, its line for an
/// `insufficient_quota` code alone. Never the words "exceeded your current quota" or "check your
/// plan and billing details", nor opencode's `provider.quota` type: a free tier's per-minute quota
/// says them on a 429 that asks for a wait, and is paced as a refusal for the rate (`rate.rs`).
static BALANCE_WORDS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    compiled(&[
        r"(?i)\binsufficient[ _-]?balance",
        r"(?i)\binsufficient[ _-]?quota",
        r"(?i)\bstatus:? 402\b",
        r"^402:",
        r"^(?:\[[^\]]*\]\s*)?ERROR: Quota exceeded\.",
        // The account caps opencode 2.4.3's own classifier names, by code or words, which no wait
        // cures (`craft_agent::opencode::stream::BALANCE_CODES`).
        r"(?i)\b(?:creditlimitexceeded|billing_error|usage_not_included)\b",
        r"(?i)\bpackage has expired\b",
        r"(?i)\bplan does not yet include\b",
    ])
});

/// Pi and agy can lead with a bare code, a code introducing a body or a plain refusal.
/// Require a matching reason for the statuses that stop or pace every task.
pub(super) fn leading_status(line: &str) -> Option<u16> {
    static COUNT: LazyLock<Option<Regex>> = LazyLock::new(|| {
        Regex::new(r"(?i)^(?:requests?|tokens?|calls?|attempts?|bytes?|ms|seconds?)\b").ok()
    });
    let trim = |c: char| c.is_whitespace() || c == '\u{feff}';
    let (digits, tail) = line.trim_start_matches(trim).split_at_checked(3)?;
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let status = digits.parse().ok()?;
    let rest = tail.trim_start_matches(trim);
    if rest.is_empty() || rest.starts_with([':', '{', '[']) || tail.starts_with(['\n', '\r']) {
        return Some(status);
    }
    if tail == rest {
        return None;
    }
    let reason = match status {
        402 => "payment required",
        429 => "too many requests",
        _ => return (!COUNT.as_ref()?.is_match(rest)).then_some(status),
    };
    let (prefix, suffix) = rest.split_at_checked(reason.len())?;
    (prefix.eq_ignore_ascii_case(reason) && !suffix.starts_with(char::is_alphanumeric))
        .then_some(status)
}

/// Pi and agy give one failed message, but independent diagnostics on stderr.
pub(super) fn status_line(host: &Host, e: &AgentError, wanted: u16) -> Option<String> {
    let (errors, stderr) = match (host.kind, e) {
        (HostKind::Agy | HostKind::Pi, AgentError::Quit { errors, stderr, .. }) => {
            (errors.as_slice(), stderr)
        }
        (HostKind::Pi, AgentError::NoAnswer { stderr, .. }) => (&[][..], stderr),
        _ => return None,
    };
    errors
        .iter()
        .filter_map(|s| plain::lines(s).find(|l| !l.is_empty()))
        .chain(plain::lines(stderr))
        .find(|line| leading_status(line) == Some(wanted))
        .map(|line| line.chars().take(200).collect())
}

/// The balance refusal, plain as it reaches a terminal and cut to 200 characters.
pub(super) fn balance_text(host: &Host, e: &AgentError, text: &str) -> Option<String> {
    status_line(host, e, 402).or_else(|| {
        text.split(['\n', '\r'])
            .map(plain::line)
            .find(|line| BALANCE_WORDS.iter().any(|re| re.is_match(line)))
            .map(|line| line.chars().take(200).collect())
    })
}

/// The stop's text for a failure `e` the provider refused for its account's balance or quota, read
/// from `host`'s own words; `None` for any other failure, and one that says the usage limit or a
/// missing login, whose own stops are read first.
pub(crate) fn balance_of(host: &Host, e: &AgentError) -> Option<String> {
    let words = host_words(host, e)?;
    let all = whole(e);
    if usage_limit_text(&all).is_some() || host.not_logged_in(&all).is_some() {
        return None;
    }
    balance_text(host, e, &words).map(|line| format!("{BALANCE}{line}"))
}

/// The cause of a stop on `limit`, as the run's log says it: a refusal for the balance or quota
/// ([`BALANCE`]) and the rate refused past the pace's bound (`AgentError::RateRefused`) name
/// themselves; any other is the account's usage limit, in the host's words.
pub(crate) fn stop_cause(limit: &str) -> String {
    if limit.starts_with(BALANCE) {
        limit.to_owned()
    } else {
        craft_step::stop::limit_cause(limit)
    }
}

/// The usage limits of opencode's own service, which reset: its types for them
/// (`craft_agent::opencode::stream::LIMIT_TYPES`, marked on its events and the type of a delegated
/// child's error) and the codes its classifier reads them by. A model's spend limit says no usage
/// limit in its words ("You've reached the spend limit for this model"), so it is read by these.
static USAGE_CAPS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    compiled(&[
        r"\bprovider\.(?:free|budget|model-budget|go)-limit\b",
        r"(?i)\b(?:freeusagelimiterror|budgetlimiterror|gousagelimiterror)\b",
    ])
});

/// The line of `text` that names a usage limit of opencode's own service, plain and cut to 200
/// characters; `None` when no line does.
pub(crate) fn usage_cap_text(text: &str) -> Option<String> {
    text.split(['\n', '\r'])
        .map(plain::line)
        .find(|l| USAGE_CAPS.iter().any(|re| re.is_match(l)))
        .map(|l| l.chars().take(200).collect())
}

/// The usage-limit stop's text for a failure `e` that, in `host`'s own words, is a usage limit of
/// opencode's own service — it resets, so the run stops as on the account's usage limit, resumed
/// after the reset — `None` for any other (realm @nick/craft, node #639).
pub(crate) fn usage_cap_of(host: &Host, e: &AgentError) -> Option<String> {
    usage_cap_text(&host_words(host, e)?)
}

/// The error the host reported for a task that gave no answer, as one line: opencode's last error
/// event and pi's failed final message, as their backends read them; Codex's last line on stderr
/// when it is one of Codex's own error shapes (`rate.rs`'s `CODEX_ERROR`) — any other `ERROR:`
/// line may be a command's output, the reviewed repository's text, and names nothing; a delegated
/// task's runtime error. `None` where the host reported none.
pub(crate) fn reported(host: &Host, e: &AgentError) -> Option<String> {
    match (host.kind, e) {
        (_, AgentError::Failed { subtype }) => runtime_words(subtype),
        (HostKind::OpenCode | HostKind::Agy | HostKind::Pi, AgentError::Quit { errors, .. }) => {
            errors.iter().rev().find_map(|e| one_line(e))
        }
        (
            HostKind::Codex,
            AgentError::Quit { stderr, .. } | AgentError::NoAnswer { stderr, .. },
        ) => {
            let last = plain::lines(stderr).rfind(|l| !l.is_empty())?;
            codex_own(&last).then(|| one_line(&last)).flatten()
        }
        _ => None,
    }
}

#[cfg(test)]
#[path = "provider_tests.rs"]
mod tests;
