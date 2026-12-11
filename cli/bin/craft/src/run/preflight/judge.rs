//! What a model's probe came to (realm @nick/craft, node #923), read by the readers a task's
//! failure is: the account's usage limit, a refusal for its balance or quota and a usage limit of
//! opencode's own service stop the run as a limit does (`provider.rs`, node #639); a missing login
//! and any other refusal the host reported in its own words — a price cap, an unknown model —
//! stop it before any task; a refusal for the request rate is the pace's to handle (`rate.rs`,
//! node #889); an error that may pass, or none the host put in words, leaves the model unchecked.

use std::sync::LazyLock;

use craft_agent::{AgentError, AgentReply};
use craft_review::plain;
use regex::Regex;

use super::super::host::Host;
use super::super::limit::usage_limit_text;
use super::super::outcome::one_line;
use super::super::provider::{balance_of, reported, usage_cap_of};
use super::super::rate::{compiled, refusal_of, whole};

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
}

/// The host's own refusal of a model on a failed exit's stderr, where no reader put a line: Codex's
/// `ERROR: The '<model>' model is not supported when using Codex with a ChatGPT account.`
/// (codex-cli 0.172.0) and pi's `Error: Model "<model>" not found. …` (pi 1.7.0), both observed —
/// an `ERROR:`/`Error:` line that names a model. Any other such line — `ERROR: stream disconnected
/// before completion`, `ERROR: Reconnecting… 1/5` — names no refusal of the model, and leaves it
/// unchecked.
static OWN_ERROR: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"^(?:\[[^\]]*\]\s*)?(?:ERROR|Error): .*(?i:\bmodel\b)").ok());

/// Words of an error that may pass: an overload, a server's fault or the way to the provider, not
/// a refusal of the model — Codex's own line for a 500 after its reconnects and its lost stream,
/// opencode's mark of a 5xx (`status <n>`) and its type for one in a delegated child's error
/// (`provider.internal`), pi's `<5xx>: <body>` among them.
static PASSING: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    compiled(&[
        r"(?i)\b(?:high demand|overloaded|service unavailable|temporarily unavailable|internal server error|bad gateway|gateway time-?out)\b",
        r"(?i)\b(?:stream (?:disconnected|closed|error)|disconnected|reconnecting|connection (?:refused|reset|closed|error|lost)|network|socket|timed out|timeout|fetch failed|econn\w+|enotfound|etimedout|unexpected eof)\b",
        r"(?i)\bstatus:? 5\d\d\b",
        r"^5\d\d: ",
        r"\bprovider\.internal\b",
    ])
});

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
        return Judged::Refused(e.to_string());
    }
    if let Some(refusal) = refusal_of(host, outcome) {
        return Judged::Said(format!(
            "refused for the request rate ({}); the run's pace takes that from here",
            refusal.said
        ));
    }
    match words(host, e) {
        Some(w) if PASSING.iter().any(|re| re.is_match(&w)) => {
            Judged::Noted(format!("its provider's error may pass: {w}"))
        }
        Some(w) => Judged::Refused(w),
        None => Judged::Noted(one_line(&e.to_string()).unwrap_or_else(|| "no reply".into())),
    }
}

/// The error the host reported for the probe, as one line: the one a task's failure would name
/// ([`reported`]), else its own error line on a failed exit's stderr ([`OWN_ERROR`]).
fn words(host: &Host, e: &AgentError) -> Option<String> {
    reported(host, e).or_else(|| {
        let (AgentError::Quit { stderr, .. } | AgentError::Exit { stderr, .. }) = e else {
            return None;
        };
        let re = OWN_ERROR.as_ref()?;
        plain::lines(stderr)
            .rfind(|l| re.is_match(l))
            .and_then(|l| one_line(&l))
    })
}

#[cfg(test)]
#[path = "judge_tests.rs"]
mod tests;
