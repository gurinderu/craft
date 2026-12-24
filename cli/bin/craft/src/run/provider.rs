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
use craft_agent::opencode::stream::{Marks, is_error_document};
use craft_review::plain;
use regex::Regex;

use super::HostKind;
use super::host::Host;
use super::limit::usage_limit_text;
use super::outcome::{child_failure, one_line, runtime_words};
use super::rate::{
    codex_own, codex_own_lines, codex_status, compiled, effective_marks, host_words_with_marks,
    provider_line, whole_with_marks,
};

/// How the stop names its cause, before the host's line.
pub(crate) const BALANCE: &str = "the provider refused for its account's balance or quota: ";

/// The mark the opencode plugin writes into a failed child's kind when the provider's body was a
/// page (`integrations/opencode/plugin/child-failure.ts`).
pub(super) const PAGE_MARK: &str = "page";

/// A refusal for the account's balance or quota as the hosts word it — only by a sign that names
/// the account's balance: a balance code (deepseek's `insufficient_balance_error`, openai's
/// `insufficient_quota` — in pi's body, or opencode's mark of it from its body,
/// `craft_agent::opencode::stream::BALANCE_CODES`, an account cap among them, or a delegated
/// child's error as the opencode plugin marks it), deepseek's words "Insufficient Balance", and
/// Codex's own `ERROR: Quota exceeded.`, its line for an `insufficient_quota` code alone. An HTTP
/// 402 status is read separately ([`balance_status_line`]): OpenCode and Codex read it
/// exclusively from their structured status slots (never from free-text `402:` or quoted
/// `status: 402`), while Pi and agy read independent leading 402 status lines from their
/// sanitized channels via [`leading_status`] (excluding counted prose such as
/// `402: requests processed before throttling`; realm @nick/craft, node #1004). Never the words
/// "exceeded your current quota" or "check your plan and billing details", nor opencode's
/// `provider.quota` type: a free tier's per-minute quota says them on a 429 that asks for a wait,
/// and is paced as a refusal for the rate (`rate.rs`).
static BALANCE_WORDS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    compiled(&[
        r"(?i)\binsufficient[ _-]?balance",
        r"(?i)\binsufficient[ _-]?quota",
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

/// Whether a delegated child's failure carries the plugin's `page` mark or an HTML page body.
pub(super) fn child_is_page(subtype: &str) -> bool {
    child_failure(subtype)
        .is_some_and(|(kind, words)| kind.split("; ").any(|m| m == PAGE_MARK) || page(words))
}

/// The 4xx statuses that refuse nothing for good: a timeout, a conflict, too early, the rate, a
/// client's closed request.
const PASSING_4XX: [u16; 5] = [408, 409, 425, 429, 499];

/// A 4xx that refuses for good, on which a preflight stops the run (`preflight/judge.rs`).
pub(super) fn lasting(status: u16) -> bool {
    (400..500).contains(&status) && !PASSING_4XX.contains(&status)
}

/// The nouns a count is made of: words may lead to the first ones ("forbidden API requests"); the
/// rest are as often what a refusal is about ("no matching records").
const UNITS: &str = "requests|responses|tokens|calls|attempts|bytes|ms|seconds|errors|items|jobs";
const LOOSE_UNITS: &str = "events|failures|entries|lines|files|pages|retries|checks|hits|counts|\
    messages|records|results|cases|warnings|alerts|occurrences|instances|incidents|exceptions|\
    faults|rejections|refusals|blocks|denials|users|widgets|payloads";

/// Whether `word` makes what it stands in a clause, never a count's noun phrase ("on all
/// requests", "after 3 attempts").
fn clause_word(word: &str) -> bool {
    const CLAUSE_WORDS: &[&str] = &[
        "for", "on", "in", "at", "to", "from", "by", "with", "without", "after", "before",
        "beyond", "during", "under", "via", "due", "until", "since", "as", "while", "when",
        "because", "if", "unless", "you", "your", "please", "cannot", "the",
    ];
    CLAUSE_WORDS.iter().any(|w| word.eq_ignore_ascii_case(w))
}

/// Whether the words after a status are a count, not a refusal: an optional number and at most two
/// plain words lead to a unit that ends the line ("forbidden API requests", "errors: 5") or opens a
/// counting phrase ("requests processed before throttling", "errors in the last minute"). Anything
/// else is a refusal, a tail that opens with punctuation or whose unit is a sentence's among them
/// (" - invalid tokens", "requests need credits"; realm @nick/craft, nodes #1006, #1010).
///
/// `phrase` says the words follow a refusal phrase they can belong to ("forbidden API requests").
/// Else — after a colon or `Payment Required` — they are a message of their own, where words lead
/// to a unit only behind a number: "insufficient tokens" refuses, "5 failed requests" counts.
fn counted(after: &str, phrase: bool) -> bool {
    static COUNT: LazyLock<Option<Regex>> = LazyLock::new(|| {
        Regex::new(&format!(
            r"(?ix) ^ \s* (?<number>\d+\s+)? (?<words>(?:[[:alnum:]][\w/-]*\s+){{0,2}}?)
            (?:(?<unit>{UNITS})|{LOOSE_UNITS}) (?:
                \W* (?:\d+\W*)? $ |
                \s+ (?:were\s+)? (?:processed|handled|served|completed|counted|logged) \b (?<by>\s+by\b)? |
                \s+ (?:for|after) \s+ \d+ \s+ \w+ \W* $ |
                (?:\s+\w+)? \s+ (?:in|over|within|during) \s+ the \s+ (?:last|past) \s+
                    (?: (?:\d+\s+)? (?:second|minute|hour|day|week|month)s? | \d+\s*[smhd] )
                    \s* (?: $ | [;,.] | [:(] \s* (?:\w+\s+)? \d+ (?:\s+of\s+\d+)? \W* $ ) |
                \s+ (?<cause>(?:were\s+)?dropped|because|(?:seen\s+)?since) \b
            )"
        ))
        .ok()
    });
    let Some(count) = COUNT.as_ref().and_then(|re| re.captures(after)) else {
        return false;
    };
    // "Requests served by this key …" and "Requests because of your region …" are a message's
    // subject, not its count; a cause behind a number ("5 requests dropped") is a count's.
    let numbered = count.name("number").is_some();
    if !phrase && (count.name("by").is_some() || (count.name("cause").is_some() && !numbered)) {
        return false;
    }
    let words = count.name("words").map_or("", |m| m.as_str());
    let first = words.split_whitespace().next();
    first.is_none_or(|first| {
        !words.split_whitespace().any(clause_word)
            && (numbered
                || (phrase && (count.name("unit").is_some() || first.eq_ignore_ascii_case("and"))))
    })
}

/// Whether what follows a refusal phrase ("Forbidden", "Not Found") leaves it a refusal: anything
/// but a count or a longer word ("forbidden-widgets"; realm @nick/craft, nodes #1006, #1010). A
/// slash joins another refusal ("Forbidden/Access denied") or a word of the same count.
fn continues_refusal(after: &str) -> bool {
    let longer = after
        .strip_prefix('-')
        .is_some_and(|rest| rest.starts_with(char::is_alphanumeric));
    !longer && !counted(after.strip_prefix('/').unwrap_or(after), true)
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

/// The status that opens `line` and what follows it.
fn opening_status(line: &str) -> Option<(u16, &str)> {
    let line = without_http_prefix(line.trim_start_matches(spacing));
    let (digits, tail) = line.trim_start_matches(spacing).split_at_checked(3)?;
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some((digits.parse().ok()?, tail))
}

fn spacing(c: char) -> bool {
    c.is_whitespace() || c == '\u{feff}'
}

/// The status that opens `line` before markup, and that markup.
fn markup_status(line: &str) -> Option<(u16, &str)> {
    let (status, tail) = opening_status(line)?;
    let body = tail.trim_start_matches(spacing);
    body.starts_with('<').then_some((status, body))
}

/// The status that opens `line` before a document whose root is `<error>` ([`is_error_document`]),
/// the provider's own answer, which may go on in `after`, the lines below it; any other markup is a
/// proxy's page, read for none. A body ends at the next line that opens with a status and markup
/// of its own, so no line is read for two bodies.
fn error_document_status(line: &str, after: &[String]) -> Option<u16> {
    let (status, body) = markup_status(line)?;
    let mut document = body.to_owned();
    for more in after.iter().take_while(|l| markup_status(l).is_none()) {
        document.push('\n');
        document.push_str(more);
    }
    is_error_document(&document).then_some(status)
}

/// A bare status, one introducing a JSON body, or a recognizable refusal; one before markup is
/// [`error_document_status`]'s to read.
/// A number alone before arbitrary prose or a count ([`counted`]) is not a status, even at the
/// start of a failed message; after `<status>:` only a [`lasting`] one is told from a count
/// (realm @nick/craft, nodes #1006, #1010).
fn leading_status(line: &str) -> Option<u16> {
    static CLAUSE_REFUSAL: LazyLock<Option<Regex>> = LazyLock::new(|| {
        Regex::new(
            r"(?ix) ^ (?:
                you\ cannot |
                invalid\ (?:api\ key|model|request) |
                unknown\ model |
                (?:the\ )?model\b.*\b(?:disabled|not\ (?:found|available|supported)|unavailable|does\ not\ exist)
            )\b",
        )
        .ok()
    });
    static REFUSAL: LazyLock<Option<Regex>> = LazyLock::new(|| {
        Regex::new(
            r"(?ix) ^ (?:
                bad\ request | unauthorized | forbidden | (?:access|permission)\ denied |
                not\ found | method\ not\ allowed | payload\ too\ large |
                unprocessable\ (?:content|entity)
            )\b",
        )
        .ok()
    });
    let (status, tail) = opening_status(line)?;
    let rest = tail.trim_start_matches(spacing);
    if rest.is_empty() || rest.starts_with(['{', '[']) {
        return Some(status);
    }
    if let Some(after_colon) = rest.strip_prefix(':') {
        let after_colon = after_colon.trim_start_matches(spacing);
        // A lasting status stops the run, a 402 at any task and the others at its preflight, so
        // each is told from a count; a passing one only paces or notes.
        return (!lasting(status) || !counted(after_colon, false)).then_some(status);
    }
    if tail == rest {
        return None;
    }
    let reason = match status {
        402 => "payment required",
        429 => "too many requests",
        _ => {
            if let Some(matched) = CLAUSE_REFUSAL.as_ref()?.find(rest) {
                // "You cannot …" opens a sentence, which counts nothing.
                let sentence = matched.as_str().eq_ignore_ascii_case("you cannot");
                return rest
                    .get(matched.end()..)
                    .is_some_and(|after| sentence || !counted(after, true))
                    .then_some(status);
            }
            let matched = REFUSAL.as_ref()?.find(rest)?;
            return rest
                .get(matched.end()..)
                .is_some_and(continues_refusal)
                .then_some(status);
        }
    };
    let (prefix, suffix) = rest.split_at_checked(reason.len())?;
    (prefix.eq_ignore_ascii_case(reason)
        && !suffix.starts_with(char::is_alphanumeric)
        && !counted(suffix, false))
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
        let lines: Vec<String> = plain::lines(&text).collect();
        lines.iter().enumerate().find_map(|(at, line)| {
            leading_status(line)
                .or_else(|| error_document_status(line, lines.get(at + 1..)?))
                .is_some_and(&wanted)
                .then(|| line.chars().take(200).collect())
        })
    })
}

/// A 402 status read from `host`'s own status channel: OpenCode and Codex read it exclusively
/// from their structured status slots (never from free-text `402:` or quoted `status: 402`),
/// while Pi and agy read independent leading 402 status lines from their sanitized channels via
/// [`leading_status`] (excluding counted prose like `402: requests processed before throttling`),
/// never from a proxy's HTML page (realm @nick/craft, nodes #639, #1001, #1004). Such a line counts
/// beside a 429 too, in either order: neither host has a status slot of its own to weigh it
/// against (node #995).
fn balance_status_line(host: &Host, e: &AgentError, extra_marks: &[Marks]) -> Option<String> {
    match (host.kind, e) {
        (_, AgentError::Failed { subtype }) => {
            let (kind, words) = child_failure(subtype)?;
            if kind.starts_with("outcome ")
                || kind.split("; ").any(|m| m == PAGE_MARK)
                || page(words)
            {
                return None;
            }
            kind.split("; ")
                .any(|m| m == craft_agent::opencode::stream::STATUS_402)
                .then(|| runtime_words(subtype))
                .flatten()
                .map(|l| l.chars().take(200).collect())
        }
        (HostKind::OpenCode, AgentError::Quit { errors, marks, .. }) => {
            let effective = effective_marks(marks, extra_marks);
            errors.iter().zip(effective.iter()).find_map(|(err, mark)| {
                (!mark.page && !page(err) && mark.status == Some(402))
                    .then(|| plain::line(err).chars().take(200).collect())
            })
        }
        (
            HostKind::Codex,
            AgentError::Quit { stderr, .. } | AgentError::NoAnswer { stderr, .. },
        ) => codex_own_lines(stderr)
            .into_iter()
            .find(|(l, is_page)| !is_page && codex_status(l) == Some(402))
            .map(|(l, _)| l.chars().take(200).collect()),
        (HostKind::Pi | HostKind::Agy, _) => status_line(host, e, |s| s == 402),
        _ => None,
    }
}

/// The balance refusal, plain as it reaches a terminal and cut to 200 characters.
pub(super) fn balance_text(
    host: &Host,
    e: &AgentError,
    text: &str,
    extra_marks: &[Marks],
) -> Option<String> {
    balance_status_line(host, e, extra_marks)
        .or_else(|| provider_line(host.kind, text, &BALANCE_WORDS))
}

/// The stop's text for a failure `e` the provider refused for its account's balance or quota, read
/// from `host`'s own words; `None` for any other failure, and one that says the usage limit or a
/// missing login, whose own stops are read first.
pub(crate) fn balance_of_with_marks(
    host: &Host,
    e: &AgentError,
    extra_marks: &[Marks],
) -> Option<String> {
    let words = host_words_with_marks(host, e, extra_marks)?;
    let all = whole_with_marks(host, e, extra_marks);
    if usage_limit_text(&all).is_some() || host.not_logged_in(&all).is_some() {
        return None;
    }
    balance_text(host, e, &words, extra_marks).map(|line| format!("{BALANCE}{line}"))
}

pub(crate) fn balance_of(host: &Host, e: &AgentError) -> Option<String> {
    balance_of_with_marks(host, e, &[])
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
pub(crate) fn usage_cap_of_with_marks(
    host: &Host,
    e: &AgentError,
    extra_marks: &[Marks],
) -> Option<String> {
    usage_cap_text(host.kind, &host_words_with_marks(host, e, extra_marks)?)
}

pub(crate) fn usage_cap_of(host: &Host, e: &AgentError) -> Option<String> {
    usage_cap_of_with_marks(host, e, &[])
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
