//! A provider's refusal for its request rate in what a task's host said (realm @nick/craft, node
//! #889): a 429, "too many requests", a rate limit by any spelling — and the wait it asked for,
//! when it named one. The runner slows its model's lane and asks such a task again, no attempt
//! spent, while it has free asks left (`craft_agent::pace`). The account's usage limit, the sustained rate limit
//! known by its words (`limit.rs`, node #715), a missing login and a refusal for the account's
//! balance or quota (`provider.rs`, node #639) are not this: they stop the run, and are read first.

mod hint;

use std::borrow::Cow;
use std::sync::LazyLock;

use craft_agent::opencode::stream::{Marks, STATUS_429, is_page};
use craft_agent::pace::Refusal;
use craft_agent::{AgentError, AgentReply};
use craft_review::plain;
use regex::Regex;

use super::HostKind;
use super::host::Host;
use super::limit::usage_limit_text;
use super::outcome::child_failure;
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

enum PreambleStep {
    /// Line holds only whitespace, XML prologs, and/or HTML comments.
    Continue,
    /// Line opens an HTML proxy document (`<html` or `<!doctype`) after optional preamble tokens.
    Page,
    /// Line carries non-preamble, non-page diagnostic text.
    Text,
}

/// Inspect one line of a potential HTML preamble after a `codex_own` line,
/// tracking multi-line `<!-- ... -->` comments across lines.
fn preamble_step(line: &str, in_comment: &mut bool) -> PreambleStep {
    let mut rest = line;
    loop {
        if *in_comment {
            let Some((_, after)) = rest.split_once("-->") else {
                return PreambleStep::Continue;
            };
            *in_comment = false;
            rest = after;
        }
        rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
        if rest.is_empty() {
            return PreambleStep::Continue;
        }
        if let Some(after) = rest.strip_prefix("<!--") {
            *in_comment = true;
            rest = after;
            continue;
        }
        if rest
            .get(..5)
            .is_some_and(|head| head.eq_ignore_ascii_case("<?xml"))
        {
            let Some((_, after)) = rest.split_once("?>") else {
                return PreambleStep::Text;
            };
            rest = after;
            continue;
        }
        let lower = rest.to_ascii_lowercase();
        return if lower.starts_with("<html") || lower.starts_with("<!doctype") {
            PreambleStep::Page
        } else {
            PreambleStep::Text
        };
    }
}

fn codex_page_tail(tail: &[String]) -> Option<&[String]> {
    let mut in_comment = false;
    for (idx, line) in tail.iter().enumerate() {
        match preamble_step(line, &mut in_comment) {
            PreambleStep::Continue => {}
            PreambleStep::Page => return tail.get(idx..),
            PreambleStep::Text => return None,
        }
    }
    None
}

/// Whether the provider's body on one of Codex's status lines ([`CODEX_STATUS`]) is markup
/// ([`is_page`]). Codex trims the body and cuts it at 1000 bytes, so a page that opens with a
/// comment shows only that on this line (codex-cli 0.179.0, observed). An `<error>` document is
/// the provider's own answer.
fn codex_markup(line: &str) -> bool {
    CODEX_STATUS
        .as_ref()
        .and_then(|re| re.find(line))
        .and_then(|m| line.get(m.end()..)?.split_once(": "))
        .is_some_and(|(_, body)| {
            let error = body
                .get(..6)
                .is_some_and(|b| b.eq_ignore_ascii_case("<error"));
            is_page(body) && !error
        })
}

fn finish_codex_chunk(chunk: &[String], own: &mut Vec<(String, bool)>, kept: &mut Vec<String>) {
    let Some((header, tail)) = chunk.split_first() else {
        return;
    };
    let mut keep = |lines: &[String]| {
        if !lines.is_empty() {
            kept.push(strip_html(&lines.join("\n")).into_owned());
        }
    };
    if !codex_own(header) {
        keep(chunk);
        return;
    }
    let is_page = if page(header) {
        keep(chunk);
        true
    } else if codex_markup(header) {
        // What the page says before its document opens is the page's too.
        keep(
            tail.iter()
                .position(|l| page(l))
                .and_then(|at| tail.get(at..))
                .unwrap_or_default(),
        );
        true
    } else if let Some(page_tail) = codex_page_tail(tail) {
        keep(page_tail);
        true
    } else {
        keep(std::slice::from_ref(header));
        keep(tail);
        false
    };
    own.push((header.clone(), is_page));
}

/// Partition Codex's `stderr` at its `ERROR: ` lines: each `codex_own` line paired with
/// whether it opens an inline or immediately-adjacent HTML proxy page, and all non-page lines
/// with proxy HTML documents stripped (realm @nick/craft, node #1001). Every `ERROR: ` line
/// starts a part of its own, so a document left open before it — a page Codex cut short, markup
/// in a command's output — never hides the usage limit or the refused model it says.
fn scan_codex_stderr(stderr: &str) -> (Vec<(String, bool)>, String) {
    static ERROR_LINE: LazyLock<Option<Regex>> =
        LazyLock::new(|| Regex::new(r"^(?:\[[^\]]*\]\s*)?ERROR: ").ok());
    let mut own = Vec::new();
    let mut kept = Vec::new();
    let mut chunk: Vec<String> = Vec::new();
    for line in plain::lines(stderr) {
        if ERROR_LINE.as_ref().is_some_and(|re| re.is_match(&line)) {
            finish_codex_chunk(&chunk, &mut own, &mut kept);
            chunk.clear();
        }
        chunk.push(line);
    }
    finish_codex_chunk(&chunk, &mut own, &mut kept);
    (own, kept.join("\n"))
}

/// Each of Codex's own provider error lines on `stderr` paired with whether that line or its
/// immediately-adjacent HTML body carries an HTML proxy page (realm @nick/craft, node #1001).
pub(super) fn codex_own_lines(stderr: &str) -> Vec<(String, bool)> {
    scan_codex_stderr(stderr).0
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

/// Strip HTML proxy documents (`<html` / `<!doctype`) using Pi's narrower document filter.
pub(super) fn strip_html(text: &str) -> Cow<'_, str> {
    if text.contains('<') {
        Cow::Owned(craft_agent::agy::pi_diagnostics(text))
    } else {
        Cow::Borrowed(text)
    }
}

/// Codex's stderr with any `codex_own` provider-error line whose inline or immediately-adjacent
/// body is an HTML proxy page removed, while preserving non-HTML diagnostics after the closed
/// HTML page and stripping any standalone HTML proxy documents (realm @nick/craft, node #1001).
pub(super) fn codex_non_page_stderr(stderr: &str) -> String {
    scan_codex_stderr(stderr).1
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

pub(super) fn effective_marks<'a>(
    quit_marks: &'a [Marks],
    extra_marks: &'a [Marks],
) -> &'a [Marks] {
    if extra_marks.is_empty() {
        quit_marks
    } else {
        extra_marks
    }
}

/// What the host itself said of a failed task, where a refusal is read — never the agent's prose
/// or a tool's output, which quote the repository and can say "rate limit" of its code: opencode's
/// error events; Codex's own rate errors; pi's error — its failed final message, or on a failed
/// exit what it printed with no event (no turn ran), never the agent's final text, which its
/// backend falls back to beside it — and its stderr; agy's result.error and stderr;
/// a delegated task's runtime error.
pub(super) fn host_words_with_marks(
    host: &Host,
    e: &AgentError,
    extra_marks: &[Marks],
) -> Option<String> {
    match (host.kind, e) {
        (_, AgentError::Failed { subtype }) => {
            (!child_is_page(subtype)).then(|| super::outcome::runtime_words(subtype))?
        }
        (HostKind::OpenCode, AgentError::Quit { errors, marks, .. }) => {
            let effective = effective_marks(marks, extra_marks);
            let lines: Vec<&str> = errors
                .iter()
                .enumerate()
                .filter(|(i, err)| !effective.get(*i).is_some_and(|m| m.page) && !page(err))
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

/// The 429 `host` itself states of an answer that was a page, as its own slot says it — opencode's
/// event status and the wait beside it, a delegated child's kind, Codex's status line up to the
/// body —, never a word of the page: a throttle asks for a wait whoever sent it, and pacing stops
/// nothing (realm @nick/craft, node #889). Pi and agy have no such slot.
fn paged_rate(host: &Host, e: &AgentError, extra_marks: &[Marks]) -> Option<String> {
    let said = match (host.kind, e) {
        (_, AgentError::Failed { subtype }) => {
            let (kind, _) = child_failure(subtype)?;
            (child_is_page(subtype) && kind.split("; ").any(|m| m == STATUS_429)).then_some(kind)
        }
        (HostKind::OpenCode, AgentError::Quit { errors, marks, .. }) => errors
            .iter()
            .zip(effective_marks(marks, extra_marks))
            .find(|(err, mark)| mark.status == Some(429) && (mark.page || page(err)))
            // The reader's own marks close the event's words (`stream::error_of`).
            .map(|(err, _)| {
                err.rfind(STATUS_429)
                    .and_then(|at| err.get(at..)?.strip_suffix(')'))
                    .unwrap_or(STATUS_429)
            }),
        (
            HostKind::Codex,
            AgentError::Quit { stderr, .. } | AgentError::NoAnswer { stderr, .. },
        ) => {
            return codex_own_lines(stderr)
                .into_iter()
                .find(|(line, is_page)| *is_page && codex_status(line) == Some(429))
                .map(|(line, _)| line.split(": <").next().unwrap_or_default().to_owned());
        }
        _ => None,
    };
    said.map(plain::line)
}

fn opencode_whole(stderr: &str, stdout: &str, errors: &[String], marks: &[Marks]) -> String {
    let kept: Vec<&str> = errors
        .iter()
        .enumerate()
        .filter(|(i, err)| !marks.get(*i).is_some_and(|m| m.page) && !page(err))
        .map(|(_, err)| err.as_str())
        .collect();
    let drop_stdout = marks.last().is_some_and(|m| m.page)
        || (!errors.is_empty() && kept.is_empty())
        || (!errors.is_empty() && stdout == errors.join("\n"));
    let stderr = strip_html(stderr);
    let stdout = if drop_stdout {
        Cow::Borrowed("")
    } else {
        strip_html(stdout)
    };
    format!("{}\n{stderr}\n{stdout}", kept.join("\n"))
}

/// All a failed task said with proxy HTML pages excluded, as the stop on the usage limit or a
/// missing login reads it (`outcome::stops`, `preflight::judge`): a failure that says either
/// outside a proxy HTML page is never a rate refusal, or the stop would be lost.
pub(super) fn whole_with_marks(host: &Host, e: &AgentError, extra_marks: &[Marks]) -> String {
    match (host.kind, e) {
        (HostKind::Agy, AgentError::Quit { stderr, errors, .. }) => {
            // For agy stdout is a copy of the failure or the agent's own text; only errors and
            // stderr speak for the host (realm @nick/craft, node #1010).
            format!("{}\n{stderr}", errors.join("\n"))
        }
        (
            HostKind::OpenCode,
            AgentError::Quit {
                stderr,
                stdout,
                errors,
                marks,
                ..
            },
        ) => opencode_whole(stderr, stdout, errors, effective_marks(marks, extra_marks)),
        (
            HostKind::Codex,
            AgentError::Quit {
                stderr,
                stdout,
                errors,
                ..
            },
        ) => {
            let errors = errors
                .iter()
                .map(|err| strip_html(err))
                .collect::<Vec<_>>()
                .join("\n");
            format!(
                "{errors}\n{}\n{}",
                codex_non_page_stderr(stderr),
                strip_html(stdout)
            )
        }
        (
            HostKind::Pi,
            AgentError::Quit {
                stderr,
                stdout,
                errors,
                ..
            },
        ) => {
            let errors = errors
                .iter()
                .map(|err| strip_html(err))
                .collect::<Vec<_>>()
                .join("\n");
            format!("{errors}\n{}\n{}", strip_html(stderr), strip_html(stdout))
        }
        (_, AgentError::Failed { subtype }) => {
            if child_is_page(subtype) {
                String::new()
            } else if let Some((_, words)) = super::outcome::child_failure(subtype) {
                words.to_owned()
            } else if page(subtype) {
                String::new()
            } else {
                subtype.clone()
            }
        }
        _ => String::new(),
    }
}

/// [`whole_with_marks`] using only the marks already attached to `e`.
pub(super) fn whole(host: &Host, e: &AgentError) -> String {
    whole_with_marks(host, e, &[])
}

/// The refusal for the request rate `outcome` is, on `host`, read from the host's own words
/// ([`host_words_with_marks`]); `None` for an answer, any other failure, and one that says the
/// usage limit, a missing login or a refusal for the account's balance or quota — a 429 for an
/// exhausted quota among them —, which stop the run instead. A page's own words say none of these,
/// but a 429 the host states of it is a refusal still ([`paged_rate`]).
pub(crate) fn refusal_of_with_marks(
    host: &Host,
    outcome: &Result<AgentReply, AgentError>,
    extra_marks: &[Marks],
) -> Option<Refusal> {
    let Err(e) = outcome else { return None };
    let words = host_words_with_marks(host, e, extra_marks).unwrap_or_default();
    let all = whole_with_marks(host, e, extra_marks);
    if usage_limit_text(&all).is_some()
        || host.not_logged_in(&all).is_some()
        || balance_text(host, e, &words, extra_marks).is_some()
        || usage_cap_text(host.kind, &words).is_some()
    {
        return None;
    }
    let paged = paged_rate(host, e, extra_marks);
    Some(Refusal {
        hint: retry_hint(&provider_words(host.kind, &words))
            .or_else(|| retry_hint(paged.as_deref()?)),
        said: status_line(host, e, |s| s == 429)
            .or_else(|| provider_line(host.kind, &words, &RATE))
            .or(paged)?,
    })
}

pub(crate) fn refusal_of(host: &Host, outcome: &Result<AgentReply, AgentError>) -> Option<Refusal> {
    refusal_of_with_marks(host, outcome, &[])
}

#[cfg(test)]
#[path = "rate_tests.rs"]
mod tests;
