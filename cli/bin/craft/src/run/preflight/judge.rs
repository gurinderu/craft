//! What a model's probe came to (realm @nick/craft, node #923), read by the readers a task's
//! failure is. The account's usage limit, a refusal for its balance or quota and a usage limit of
//! opencode's own service stop the run as a limit does (`provider.rs`, node #639); a refusal for
//! the request rate is the pace's (`rate.rs`, node #889). The run stops before any task only on a
//! clear refusal ([`Marked::refuses`]): a missing login, a 4xx the provider answered of the
//! request other than a passing one, or with no status a refusal type opencode gives it — each
//! read from what the host marked, never from the words ([`marked`]), and never on a proxy's page
//! — or the host's own line refusing the model. Anything else — a proxy's page, a lost way to the
//! provider, a server's fault, an abort, words that name no refusal — leaves the model unchecked:
//! a degraded note, and the run goes on.

use std::sync::LazyLock;

use craft_agent::opencode::stream::{Marks, REFUSAL_TYPES, is_page};
use craft_agent::{AgentError, AgentReply};
use craft_review::plain;
use regex::Regex;

use super::super::HostKind;
use super::super::host::Host;
use super::super::limit::usage_limit_text;
use super::super::outcome::{child_failure, one_line};
use super::super::provider::{balance_of, leading_status, reported, usage_cap_of};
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

/// Codex's own line refusing a model on its stderr, `ERROR: The '<model>' model is not supported
/// when using Codex with a ChatGPT account.` (codex-cli 0.172.0, observed) — its shape alone: Codex
/// prints the agent's commands' output on the same stderr, so any other `ERROR:` line may be a
/// tool's (realm @nick/craft, node #914).
static CODEX_REFUSAL: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r"^(?:\[[^\]]*\]\s*)?ERROR: The '[^']*' model is not supported\b").ok()
});

/// pi's own line refusing a model, on a failed exit's stderr: `Error: Model "<model>" not found.
/// …` (pi 1.7.0, observed) — an `ERROR:`/`Error:` line that says a model is not found, not
/// supported, not available, does not exist, or is unknown, invalid or unsupported.
static OWN_REFUSAL: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^(?:\[[^\]]*\]\s*)?error: .*(?:\bmodel\b.*\b(?:not (?:found|supported|available)|does not exist)\b|\b(?:unknown|invalid|unsupported) model\b)",
    )
    .ok()
});

/// Codex's own line for a provider's answer: `unexpected status <n>` or `last status: <n>`.
static CODEX_STATUS: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(
        r"^(?:\[[^\]]*\]\s*)?ERROR: (?:unexpected status|exceeded retry limit, last status:) (\d{3})\b",
    )
    .ok()
});

/// The status in a delegated child's kind, as the plugin writes it: `status <n>`.
static MARKED_STATUS: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"\bstatus (\d{3})\b").ok());

/// The mark the opencode plugin writes into a failed child's kind when the provider's body was a
/// page (`integrations/opencode/plugin/child-failure.ts`).
const PAGE_MARK: &str = "page";

/// opencode's refusal types ([`REFUSAL_TYPES`]), as a delegated child's kind says them.
static REFUSAL_TYPE: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"\bprovider\.(?:invalid-request|no-route)\b").ok());

/// A page a proxy answered in the provider's place — Cloudflare's challenge among them —, never the
/// provider's word on the model.
static PAGE: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"(?i)<html|<!doctype").ok());

/// agy's result.error may prefix the body with a status and a reason phrase.
fn agy_page(message: &str) -> bool {
    static PREFIX: LazyLock<Option<Regex>> = LazyLock::new(|| {
        Regex::new(
            r"(?ix) ^ [0-9]{3} \s* :? \s* (?:
                [a-z][a-z\ \t-]*[:\r\n] |
                bad\ request | unauthorized | payment\ required | forbidden | not\ found |
                access\ denied | proxy\ authentication\ required | request\ timeout |
                too\ many\ requests | internal\ server\ error | bad\ gateway |
                service\ unavailable | gateway\ timeout
            )? \s* :? $",
        )
        .ok()
    });
    is_page(message)
        || message.split_once('<').is_some_and(|(prefix, _)| {
            let prefix = prefix.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
            PREFIX.as_ref().is_some_and(|re| re.is_match(prefix))
        })
}

// agy repeats result.error in stdout. On a proxy page only stderr can speak for the host.
fn proxy_diagnostics(
    host: &Host,
    outcome: &Result<AgentReply, AgentError>,
) -> Option<Result<AgentReply, AgentError>> {
    let Err(AgentError::Quit {
        errors,
        stderr,
        code,
        spent,
        ..
    }) = outcome
    else {
        return None;
    };
    if host.kind != HostKind::Agy || !agy_page(errors.last()?) {
        return None;
    }
    Some(Err(AgentError::Quit {
        code: *code,
        stderr: stderr.clone(),
        stdout: String::new(),
        errors: Vec::new(),
        spent: spent.clone(),
    }))
}

/// The 4xx statuses that refuse nothing for good: a timeout, a conflict, too early, the rate, a
/// client's closed request.
const PASSING_4XX: [u16; 5] = [408, 409, 425, 429, 499];

/// What the probe's `outcome` came to on `host`, `marks` what an opencode probe's error events
/// carried apart from their words (`craft_agent::opencode::stream::Marks`).
pub(crate) fn judged(
    host: &Host,
    outcome: &Result<AgentReply, AgentError>,
    marks: &[Marks],
) -> Judged {
    let without_page = proxy_diagnostics(host, outcome);
    let outcome = without_page.as_ref().unwrap_or(outcome);
    let e = match outcome {
        // An unusable agy stream need not contain a model reply (realm @nick/craft, node #995).
        Err(AgentError::NoAnswer { stderr, .. }) if host.kind == HostKind::Agy => {
            return Judged::Noted(one_line(stderr).unwrap_or_else(|| "no reply".into()));
        }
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
    if let Some(line) = own_refusal(host.kind, e) {
        return Judged::Refused(line);
    }
    let refuses = marked(host, e, marks).is_some_and(|m| m.refuses());
    match reported(host, e) {
        Some(w) if refuses => Judged::Refused(w),
        Some(w) => Judged::Noted(format!(
            "its provider's error names no refusal of the model: {w}"
        )),
        None if without_page.is_some() => Judged::Noted("a proxy returned a page".into()),
        None => Judged::Noted(one_line(&e.to_string()).unwrap_or_else(|| "no reply".into())),
    }
}

/// What a host marked of the provider's answer, apart from its words.
struct Marked {
    status: Option<u16>,
    /// opencode typed it a refusal of the request ([`REFUSAL_TYPE`]).
    typed: bool,
    /// The provider's answer is a proxy's page: its body (`stream::is_page` of `craft_agent`'s
    /// opencode reader, the plugin's `page` mark) or its words ([`PAGE`]).
    page: bool,
}

impl Marked {
    /// A clear refusal, never on a proxy's page: a 4xx other than [`PASSING_4XX`], typed or not;
    /// with no status, an opencode refusal type (`provider.no-route`, a model with no route).
    fn refuses(&self) -> bool {
        if self.page {
            return false;
        }
        match self.status {
            Some(s) => (400..500).contains(&s) && !PASSING_4XX.contains(&s),
            None => self.typed,
        }
    }
}

/// What `host` marked of the provider's answer in the failure `e`, only where the host marks it,
/// never from its words: an opencode error event's own status and type (`marks`, its last), a
/// delegated child's kind as the plugin wrote it, Codex's own status line, pi's leading status.
fn marked(host: &Host, e: &AgentError, marks: &[Marks]) -> Option<Marked> {
    let first = |re: &LazyLock<Option<Regex>>, text: &str| {
        re.as_ref()?
            .captures(text)?
            .get(1)
            .and_then(|m| m.as_str().parse::<u16>().ok())
    };
    let page = |words: &str| PAGE.as_ref().is_some_and(|re| re.is_match(words));
    let typed = |kind: &str| REFUSAL_TYPE.as_ref().is_some_and(|re| re.is_match(kind));
    Some(match (host.kind, e) {
        (_, AgentError::Failed { subtype }) => {
            let (kind, words) = child_failure(subtype)?;
            Marked {
                status: first(&MARKED_STATUS, kind),
                typed: typed(kind),
                page: kind.split("; ").any(|m| m == PAGE_MARK) || page(words),
            }
        }
        (HostKind::OpenCode, AgentError::Quit { errors, .. }) => {
            let mark = marks.last()?;
            Marked {
                status: mark.status.and_then(|s| u16::try_from(s).ok()),
                typed: REFUSAL_TYPES.contains(&mark.kind.as_str()),
                page: mark.page || page(errors.last().map_or("", String::as_str)),
            }
        }
        (
            HostKind::Codex,
            AgentError::Quit { stderr, .. } | AgentError::NoAnswer { stderr, .. },
        ) => {
            let line = plain::lines(stderr).rfind(|l| codex_own(l))?;
            Marked {
                status: first(&CODEX_STATUS, &line),
                typed: false,
                page: page(&line),
            }
        }
        (HostKind::Pi | HostKind::Agy, AgentError::Quit { errors, .. }) => {
            let last = errors.last()?;
            Marked {
                status: leading_status(last),
                // Antigravity's result.error names a bad slug before contacting the provider
                // (realm @nick/craft, node #994).
                typed: host.kind == HostKind::Agy && last.starts_with("invalid model selection ("),
                page: page(last),
            }
        }
        _ => return None,
    })
}

/// The host's own line refusing the model on a failed exit's stderr: Codex's by its shape alone
/// ([`CODEX_REFUSAL`]), another host's ([`OWN_REFUSAL`]) never one of Codex's provider lines,
/// which are read by their status.
fn own_refusal(kind: HostKind, e: &AgentError) -> Option<String> {
    let (AgentError::Quit { stderr, .. } | AgentError::Exit { stderr, .. }) = e else {
        return None;
    };
    let re = match kind {
        HostKind::Codex => CODEX_REFUSAL.as_ref()?,
        HostKind::Pi | HostKind::Agy | HostKind::OpenCode => OWN_REFUSAL.as_ref()?,
    };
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
