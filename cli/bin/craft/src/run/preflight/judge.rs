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

use craft_agent::opencode::stream::{Marks, REFUSAL_TYPES};
use craft_agent::{AgentError, AgentReply};
use craft_review::plain;
use regex::Regex;

use super::super::HostKind;
use super::super::host::Host;
use super::super::limit::usage_limit_text;
use super::super::outcome::{child_failure, one_line};
use super::super::provider::{
    PAGE_MARK, balance_of_with_marks, lasting, page, reported, status_line, usage_cap_of_with_marks,
};
use super::super::rate::{
    AGY_SELECTION, codex_non_page_stderr, codex_own, codex_own_lines, codex_status,
    effective_marks, refusal_of_with_marks, strip_html, whole_with_marks,
};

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

/// The status in a delegated child's kind, as the plugin writes it: `status <n>`.
static MARKED_STATUS: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"\bstatus (\d{3})\b").ok());

/// opencode's refusal types ([`REFUSAL_TYPES`]), as a delegated child's kind says them.
static REFUSAL_TYPE: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"\bprovider\.(?:invalid-request|no-route)\b").ok());

fn noted(host: &Host, e: &AgentError) -> Judged {
    match reported(host, e) {
        Some(w) => Judged::Noted(format!(
            "its provider's error names no refusal of the model: {w}"
        )),
        None => Judged::Noted(one_line(&e.to_string()).unwrap_or_else(|| "no reply".into())),
    }
}

/// What the probe's `outcome` came to on `host`, `marks` what an opencode probe's error events
/// carried apart from their words (`craft_agent::opencode::stream::Marks`).
pub(crate) fn judged(
    host: &Host,
    outcome: &Result<AgentReply, AgentError>,
    marks: &[Marks],
) -> Judged {
    let e = match outcome {
        // An unusable agy stream need not contain a model reply (realm @nick/craft, node #995).
        Err(AgentError::NoAnswer { stderr, .. }) if host.kind == HostKind::Agy => {
            return Judged::Noted(one_line(stderr).unwrap_or_else(|| "no reply".into()));
        }
        // pi's stderr holds only pi's own words, so a refusal there outweighs bare output and an
        // assistant message alike (node #1031).
        Err(e @ AgentError::NoAnswer { .. }) if host.kind == HostKind::Pi => {
            return refusal(host, outcome, e, marks).unwrap_or(Judged::Fine);
        }
        // A reply with no answer block, or refused tool uses, still came from the model.
        Ok(_) | Err(AgentError::NoAnswer { .. } | AgentError::Denied { .. }) => {
            return Judged::Fine;
        }
        Err(e) => e,
    };
    refusal(host, outcome, e, marks).unwrap_or_else(|| noted(host, e))
}

/// The limit, the refusal or the lost process the failure `e` of `outcome` says; `None` when it
/// says none.
fn refusal(
    host: &Host,
    outcome: &Result<AgentReply, AgentError>,
    e: &AgentError,
    marks: &[Marks],
) -> Option<Judged> {
    let mark = marked(host, e, marks);
    let all = whole_with_marks(host, e, marks);
    if let Some(limit) = usage_cap_of_with_marks(host, e, marks).or_else(|| usage_limit_text(&all))
    {
        return Some(Judged::Limit(limit));
    }
    if let Some(login) = host.not_logged_in(&all) {
        return Some(Judged::Refused(login));
    }
    if let Some(balance) = balance_of_with_marks(host, e, marks) {
        return Some(Judged::Limit(balance));
    }
    if let AgentError::HostGone(_) = e {
        return Some(Judged::Gone(e.to_string()));
    }
    if let Some(refusal) = refusal_of_with_marks(host, outcome, marks) {
        return Some(Judged::Said(format!(
            "refused for the request rate ({}); the run's pace takes that from here",
            refusal.said
        )));
    }
    if let Some(line) = own_refusal(host.kind, e) {
        return Some(Judged::Refused(line));
    }
    if let Some(line) = status_line(host, e, lasting) {
        return Some(Judged::Refused(line));
    }
    if mark.is_some_and(|m| m.refuses())
        && let Some(w) = reported(host, e)
    {
        return Some(Judged::Refused(w));
    }
    None
}

/// What a host marked of the provider's answer, apart from its words.
struct Marked {
    status: Option<u16>,
    /// opencode typed it a refusal of the request ([`REFUSAL_TYPE`]).
    typed: bool,
    /// The provider's answer is a proxy's page: its body (`stream::is_page` of `craft_agent`'s
    /// opencode reader, the plugin's `page` mark) or its words ([`page`]).
    page: bool,
}

impl Marked {
    /// A clear refusal, never on a proxy's page: a 4xx other than a passing one ([`lasting`]), typed or not;
    /// with no status, an opencode refusal type (`provider.no-route`, a model with no route).
    fn refuses(&self) -> bool {
        if self.page {
            return false;
        }
        match self.status {
            Some(s) => lasting(s),
            None => self.typed,
        }
    }
}

/// What `host` marked of the provider's answer in the failure `e`, only where the host marks it,
/// never from its words: an opencode error event's own status and type (`marks`, its last), a
/// delegated child's kind as the plugin wrote it, Codex's own status line, agy's invalid selection.
fn marked(host: &Host, e: &AgentError, marks: &[Marks]) -> Option<Marked> {
    let first = |re: &LazyLock<Option<Regex>>, text: &str| {
        re.as_ref()?
            .captures(text)?
            .get(1)
            .and_then(|m| m.as_str().parse::<u16>().ok())
    };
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
        (
            HostKind::OpenCode,
            AgentError::Quit {
                errors,
                marks: quit_marks,
                ..
            },
        ) => {
            let effective = effective_marks(quit_marks, marks);
            let last_err = errors.last().map_or("", String::as_str);
            match effective.last() {
                Some(mark) => Marked {
                    status: mark.status.and_then(|s| u16::try_from(s).ok()),
                    typed: REFUSAL_TYPES.contains(&mark.kind.as_str()),
                    page: mark.page || page(last_err),
                },
                None if page(last_err) => Marked {
                    status: None,
                    typed: false,
                    page: true,
                },
                None => return None,
            }
        }
        (
            HostKind::Codex,
            AgentError::Quit { stderr, .. } | AgentError::NoAnswer { stderr, .. },
        ) => {
            let (line, is_page) = codex_own_lines(stderr).pop()?;
            Marked {
                status: codex_status(&line),
                typed: false,
                page: is_page,
            }
        }
        (HostKind::Agy, AgentError::Quit { errors, .. }) => {
            let last = errors.last()?;
            Marked {
                status: None,
                typed: last.starts_with(AGY_SELECTION),
                page: false, // The agy transport already removed pages (realm @nick/craft, node #995).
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
    let stderr = match kind {
        HostKind::Pi | HostKind::OpenCode => strip_html(stderr),
        HostKind::Codex => std::borrow::Cow::Owned(codex_non_page_stderr(stderr)),
        HostKind::Agy => std::borrow::Cow::Borrowed(stderr.as_str()),
    };
    plain::lines(&stderr)
        .rfind(|l| re.is_match(l) && !codex_own(l))
        .and_then(|l| one_line(&l))
}

#[cfg(test)]
#[path = "judge_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "judge_rows_tests.rs"]
mod rows;

#[cfg(test)]
#[path = "judge_pi_tests.rs"]
mod pi_runs;
