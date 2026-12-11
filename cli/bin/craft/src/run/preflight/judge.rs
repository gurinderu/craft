//! What a model's probe came to (realm @nick/craft, node #923), read by the readers a task's
//! failure is. The account's usage limit, a refusal for its balance or quota and a usage limit of
//! opencode's own service stop the run as a limit does (`provider.rs`, node #639); a refusal for
//! the request rate is the pace's (`rate.rs`, node #889). The run stops before any task only on a
//! clear refusal ([`refusal`]): a missing login, a 4xx the provider answered of the request, a
//! refusal type opencode gives it, or the host's own line refusing the model. Anything else — a
//! lost way to the provider, a server's fault, an abort, words that name no refusal — leaves the
//! model unchecked: a degraded note, and the run goes on.

use std::sync::LazyLock;

use craft_agent::{AgentError, AgentReply};
use craft_review::plain;
use regex::Regex;

use super::super::HostKind;
use super::super::host::Host;
use super::super::limit::usage_limit_text;
use super::super::outcome::{one_line, runtime_words};
use super::super::provider::{balance_of, reported, usage_cap_of};
use super::super::rate::{codex_own, refusal_of, whole};

/// What a probe came to.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Judged {
    /// The model answered.
    Fine,
    /// Not a refusal of the model, said in the log: the provider refused for its request rate.
    Said(String),
    /// The model is unchecked, why: a degraded note.
    Noted(String),
    /// The limit's text, as a round's limit goes to the submit.
    Limit(String),
    /// Refused, in the host's own words: the run stops before any task.
    Refused(String),
    /// The process a delegated run hands its tasks to stopped answering, why: the run stops
    /// before any task, no refusal of the model.
    Gone(String),
}

/// The host's own line refusing a model, on a failed exit's stderr: Codex's `ERROR: The '<model>'
/// model is not supported when using Codex with a ChatGPT account.` (codex-cli 0.172.0) and pi's
/// `Error: Model "<model>" not found. …` (pi 1.7.0), both observed — an `ERROR:`/`Error:` line
/// that says a model is not found, not supported, not available, does not exist, or is unknown,
/// invalid or unsupported. Codex's own provider lines are read by their status instead.
static OWN_REFUSAL: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^(?:\[[^\]]*\]\s*)?error: .*(?:\bmodel\b.*\b(?:not (?:found|supported|available)|does not exist)\b|\b(?:unknown|invalid|unsupported) model\b)",
    )
    .ok()
});

/// opencode's marks after an error's words (`craft_agent::opencode::stream`'s `error_of`): the
/// last bracketed group of the line, never a number or type the words quote.
static TRAILING: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"\(([^()]*)\)\s*$").ok());

/// Codex's own line for a provider's answer: `unexpected status <n>` or `last status: <n>`.
static CODEX_STATUS: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(
        r"^(?:\[[^\]]*\]\s*)?ERROR: (?:unexpected status|exceeded retry limit, last status:) (\d{3})\b",
    )
    .ok()
});

/// The status in a host's marks: opencode's and a delegated child's `status <n>`.
static MARKED_STATUS: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"\bstatus (\d{3})\b").ok());

/// pi's failed message, which leads with the provider's status (`402: {…}`, `500 The server…`).
static LEADING_STATUS: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"^(\d{3})\b").ok());

/// opencode's refusal types (`craft_agent::opencode::stream::REFUSAL_TYPES`), as its marks and a
/// delegated child's kind say them.
static REFUSAL_TYPE: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"\bprovider\.(?:invalid-request|no-route)\b").ok());

/// A page a proxy answered in the provider's place — Cloudflare's challenge among them —, never the
/// provider's word on the model.
static PAGE: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"(?i)<html|<!doctype").ok());

/// The 4xx statuses that refuse nothing for good: a timeout, a conflict, too early, the rate.
const PASSING_4XX: [u16; 4] = [408, 409, 425, 429];

/// What the probe's `outcome` came to on `host`.
pub(crate) fn judged(host: &Host, outcome: &Result<AgentReply, AgentError>) -> Judged {
    let e = match outcome {
        // A reply with no answer block, or refused tool uses, still came from the model.
        Ok(_) | Err(AgentError::NoAnswer { .. } | AgentError::Denied { .. }) => {
            return Judged::Fine;
        }
        Err(e) => e,
    };
    let all = whole(e);
    if let Some(limit) = usage_cap_of(host, e)
        .or_else(|| balance_of(host, e))
        .or_else(|| usage_limit_text(&all))
    {
        return Judged::Limit(limit);
    }
    if let Some(login) = host.not_logged_in(&all) {
        return Judged::Refused(login);
    }
    if let AgentError::HostGone(_) = e {
        return Judged::Gone(e.to_string());
    }
    if let Some(refusal) = refusal_of(host, outcome) {
        return Judged::Said(format!(
            "refused for the request rate ({}); the run's pace takes that from here",
            refusal.said
        ));
    }
    if let Some(line) = own_refusal(e) {
        return Judged::Refused(line);
    }
    let refuses = marked(host, e).is_some_and(|m| m.refuses());
    match reported(host, e) {
        Some(w) if refuses => Judged::Refused(w),
        Some(w) => Judged::Noted(format!(
            "its provider's error names no refusal of the model: {w}"
        )),
        None => Judged::Noted(one_line(&e.to_string()).unwrap_or_else(|| "no reply".into())),
    }
}

/// What a host marked of the provider's answer, apart from its words.
struct Marked {
    status: Option<u16>,
    /// opencode typed it a refusal of the request ([`REFUSAL_TYPE`]).
    typed: bool,
    /// The words are a proxy's page ([`PAGE`]).
    page: bool,
}

impl Marked {
    /// A clear refusal: an opencode refusal type, or a 4xx other than [`PASSING_4XX`] not on a
    /// proxy's page.
    fn refuses(&self) -> bool {
        self.typed
            || self
                .status
                .is_some_and(|s| (400..500).contains(&s) && !PASSING_4XX.contains(&s))
                && !self.page
    }
}

/// What `host` marked of the provider's answer in the failure `e`, read whole — never from a line
/// cut for the log — and only where the host marks it: opencode's last error's trailing group, a
/// delegated child's kind, Codex's own status line, pi's leading status.
fn marked(host: &Host, e: &AgentError) -> Option<Marked> {
    let first = |re: &LazyLock<Option<Regex>>, text: &str| {
        re.as_ref()?
            .captures(text)?
            .get(1)
            .map(|m| m.as_str().to_owned())
    };
    let (marks, status, words) = match (host.kind, e) {
        (_, AgentError::Failed { subtype }) => {
            let said = runtime_words(subtype)?;
            let (kind, words) = said.split_once(": ").unwrap_or((said.as_str(), ""));
            (
                kind.to_owned(),
                first(&MARKED_STATUS, kind),
                words.to_owned(),
            )
        }
        (HostKind::OpenCode, AgentError::Quit { errors, .. }) => {
            let last = errors.last()?;
            let marks = first(&TRAILING, last).unwrap_or_default();
            let status = first(&MARKED_STATUS, &marks);
            (marks, status, last.clone())
        }
        (
            HostKind::Codex,
            AgentError::Quit { stderr, .. } | AgentError::NoAnswer { stderr, .. },
        ) => {
            let line = plain::lines(stderr).rfind(|l| codex_own(l))?;
            (String::new(), first(&CODEX_STATUS, &line), line)
        }
        (HostKind::Pi, AgentError::Quit { errors, .. }) => {
            let last = errors.last()?;
            (String::new(), first(&LEADING_STATUS, last), last.clone())
        }
        _ => return None,
    };
    Some(Marked {
        status: status.and_then(|s| s.parse().ok()),
        typed: REFUSAL_TYPE.as_ref().is_some_and(|re| re.is_match(&marks)),
        page: PAGE.as_ref().is_some_and(|re| re.is_match(&words)),
    })
}

/// The host's own line refusing the model on a failed exit's stderr ([`OWN_REFUSAL`]), never one of
/// Codex's own provider lines, which are read by their status.
fn own_refusal(e: &AgentError) -> Option<String> {
    let (AgentError::Quit { stderr, .. } | AgentError::Exit { stderr, .. }) = e else {
        return None;
    };
    let re = OWN_REFUSAL.as_ref()?;
    plain::lines(stderr)
        .rfind(|l| re.is_match(l) && !codex_own(l))
        .and_then(|l| one_line(&l))
}

#[cfg(test)]
#[path = "judge_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "judge_rows_tests.rs"]
mod rows;
