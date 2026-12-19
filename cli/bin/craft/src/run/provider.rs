//! A provider's error in what a task's host itself said (realm @nick/craft, node #639) — never the
//! agent's prose or a tool's output, which quote the repository: read from the same host words
//! as a refusal for the request rate (`rate.rs`). A refusal for the account's balance or quota —
//! a 402, "Insufficient Balance", `insufficient_quota`, a credit balance too low — fails every
//! later task the same way until the account is paid, so it stops the run as the usage limit does,
//! resumable; any other error the host reported for a task that gave no answer is named in its
//! failure rather than only that no answer came back.

use std::borrow::Cow;
use std::sync::LazyLock;

use craft_agent::AgentError;
use craft_review::plain;
use regex::Regex;

use super::HostKind;
use super::host::Host;
use super::limit::usage_limit_text;
use super::outcome::{one_line, runtime_words};
use super::rate::{codex_own, compiled, host_words, provider_line, whole};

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

/// A proxy's HTML page in a diagnostic from a host that doesn't strip pages.
pub(super) fn page(words: &str) -> bool {
    static PAGE: LazyLock<Option<Regex>> =
        LazyLock::new(|| Regex::new(r"(?i)<html|<!doctype").ok());
    PAGE.as_ref().is_some_and(|re| re.is_match(words))
}

/// Only after a recognizable refusal: a clause or another number before
/// the first unit makes it part of the explanation ("Forbidden after 3
/// attempts"), not a count ("forbidden requests after 3 attempts", #1010).
fn quantity(rest: &str) -> bool {
    const CLAUSE_WORDS: &[&str] = &[
        "you", "cannot", "for", "to", "on", "while", "when", "because", "since", "as",
    ];
    static COUNT: LazyLock<Option<Regex>> = LazyLock::new(|| {
        Regex::new(
            r"(?ix) ^ (?:[\w/-]+\s+)*?
                (?:requests|responses|tokens|calls|attempts|bytes|ms|seconds|errors|items|jobs)\b",
        )
        .ok()
    });
    COUNT
        .as_ref()
        .and_then(|re| re.find(rest))
        .is_some_and(|m| {
            !m.as_str().split_whitespace().any(|word| {
                word.bytes().all(|b| b.is_ascii_digit())
                    || CLAUSE_WORDS.iter().any(|w| word.eq_ignore_ascii_case(w))
            })
        })
}

/// Strip an optional `HTTP` or `HTTP/<version>` prefix before a status line.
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

/// A bare status, one introducing a body, or a recognizable refusal.
/// A number alone before arbitrary prose is not a status, even at the
/// start of a failed message (realm @nick/craft, nodes #1006, #1010).
fn leading_status(line: &str) -> Option<u16> {
    static REFUSAL: LazyLock<Option<Regex>> = LazyLock::new(|| {
        Regex::new(
            r"(?ix) ^ (?:
                you\ cannot | bad\ request | unauthorized | forbidden | (?:access|permission)\ denied |
                not\ found | method\ not\ allowed | payload\ too\ large |
                invalid\ (?:api\ key|model|request) | unknown\ model | unprocessable\ (?:content|entity) |
                (?:the\ )?model\b.*\b(?:disabled|not\ (?:found|available|supported)|unavailable|does\ not\ exist)
            )\b",
        )
        .ok()
    });
    let trim = |c: char| c.is_whitespace() || c == '\u{feff}';
    let line = without_http_prefix(line.trim_start_matches(trim));
    let (digits, tail) = line.trim_start_matches(trim).split_at_checked(3)?;
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let status = digits.parse().ok()?;
    let rest = tail.trim_start_matches(trim);
    if rest.is_empty() || rest.starts_with([':', '{', '[']) {
        return Some(status);
    }
    if tail == rest {
        return None;
    }
    let reason = match status {
        402 => "payment required",
        429 => "too many requests",
        _ => return (REFUSAL.as_ref()?.is_match(rest) && !quantity(rest)).then_some(status),
    };
    let (prefix, suffix) = rest.split_at_checked(reason.len())?;
    (prefix.eq_ignore_ascii_case(reason) && !suffix.starts_with(char::is_alphanumeric))
        .then_some(status)
}

/// Each diagnostic channel separately. Strip pages before both status and word
/// matching; agy already did so in its transport (realm @nick/craft, node #995).
pub(super) fn channels(
    kind: HostKind,
    e: &AgentError,
) -> Option<impl Iterator<Item = Cow<'_, str>>> {
    let (errors, stderr) = match (kind, e) {
        (HostKind::Agy | HostKind::Pi, AgentError::Quit { errors, stderr, .. }) => {
            (errors.as_slice(), stderr)
        }
        (HostKind::Pi, AgentError::NoAnswer { stderr, .. }) => (&[][..], stderr),
        _ => return None,
    };
    let pi = kind == HostKind::Pi;
    Some(
        errors
            .iter()
            .chain(std::iter::once(stderr))
            .map(move |text| {
                if pi && text.contains('<') {
                    Cow::Owned(craft_agent::agy::pi_diagnostics(text))
                } else {
                    Cow::Borrowed(text.as_str())
                }
            }),
    )
}

/// A standalone status can follow another diagnostic in either channel.
pub(super) fn status_line(
    host: &Host,
    e: &AgentError,
    wanted: impl Fn(u16) -> bool,
) -> Option<String> {
    channels(host.kind, e)?.find_map(|text| {
        plain::lines(&text).find_map(|line| {
            leading_status(&line)
                .is_some_and(&wanted)
                .then(|| line.chars().take(200).collect())
        })
    })
}

/// The balance refusal, plain as it reaches a terminal and cut to 200 characters.
pub(super) fn balance_text(host: &Host, e: &AgentError, text: &str) -> Option<String> {
    status_line(host, e, |s| s == 402).or_else(|| provider_line(host.kind, text, &BALANCE_WORDS))
}

/// The stop's text for a failure `e` the provider refused for its account's balance or quota, read
/// from `host`'s own words; `None` for any other failure, and one that says the usage limit or a
/// missing login, whose own stops are read first.
pub(crate) fn balance_of(host: &Host, e: &AgentError) -> Option<String> {
    let words = host_words(host, e)?;
    let all = whole(host, e);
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
pub(super) fn usage_cap_text(kind: HostKind, text: &str) -> Option<String> {
    provider_line(kind, text, &USAGE_CAPS)
}

/// The usage-limit stop's text for a failure `e` that, in `host`'s own words, is a usage limit of
/// opencode's own service — it resets, so the run stops as on the account's usage limit, resumed
/// after the reset — `None` for any other (realm @nick/craft, node #639).
pub(crate) fn usage_cap_of(host: &Host, e: &AgentError) -> Option<String> {
    usage_cap_text(host.kind, &host_words(host, e)?)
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
