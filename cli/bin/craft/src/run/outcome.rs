//! What came of one task's process, by the one rule both hosts follow (realm @nick/craft, node
//! #453): an answer is written to the task's answer file; past the deadline the task is abandoned;
//! a failure that says the account's usage limit, that the host is not logged in, that the provider
//! refused for the account's balance or quota in the host's own words (`provider.rs`, node #639),
//! or — in a delegated run — that the process running the tasks stopped answering
//! (`AgentError::HostGone`), stops the run;
//! any other failure, and a process that gave no answer, is left unanswered — the binary hands it
//! out again; a process the host refused tool uses to and that gave no answer could not look — when
//! nothing it tried went through or a refusal was aimed at the task's own files — and is answered
//! so where its schema lets it say that, and one that answered despite refusals is said degraded
//! (realm @nick/craft, node #857).

mod refused;

pub(crate) use refused::refused_notes;

use craft_agent::{AgentError, AgentReply};
use craft_review::{blocked, plain};

use super::HostKind;
use super::host::Host;
use super::limit::usage_limit_text;
use super::provider::{balance_of, usage_cap_of};
use super::rate::quit_text;
use super::task::Task;

/// One task's outcome.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Outcome {
    Answered,
    /// It answered though the host refused some of its tool uses: its answer is written, and these
    /// are the refused tool uses, each once, for the round's degraded note that says it may rest on
    /// less than its task asked it to read (realm @nick/craft, node #857).
    AnsweredRefused(Vec<String>),
    Abandoned,
    /// The usage limit, as the host said it — or the provider's refusal for the request rate past
    /// the pace's bound, or for the account's balance or quota, its cause named.
    Limit(String),
    /// Why the host is not logged in, and how to log in.
    Login(String),
    /// Why the process a delegated run hands its tasks to stopped answering (delegate.rs).
    Gone(String),
    /// `said`: the last line the process wrote when it wrote one — on stderr, but for an opencode
    /// task that gave no answer the last line of its reply text that says something, on stdout
    /// ([`last_words`]). `wrote`: what the
    /// agent's process said of why it gave no answer, as one line — its last error event, else its
    /// last stderr line; a delegated task's runtime error — never craft's own reason, `None` when
    /// it said nothing — for the stop on a round that died whole (realm @nick/craft, node #666).
    Unanswered {
        why: String,
        said: Option<String>,
        wrote: Option<String>,
    },
    /// The run stopped before the task's turn came.
    NotStarted,
    /// It answered that it could not look, with why: its answer is written, and the binary fails
    /// the task with that reason (realm @nick/craft, node #511).
    Blocked(String),
}

impl Outcome {
    /// The log line of an outcome that is not an answer.
    pub(crate) fn log_line(&self) -> Option<String> {
        match self {
            // A refused answer's note is the round's degraded note, said apart.
            Self::Answered | Self::AnsweredRefused(_) | Self::NotStarted => None,
            Self::Abandoned => Some("abandoned — past its deadline".into()),
            Self::Limit(t) => Some(format!("limit — {t}")),
            Self::Login(t) => Some(format!("login — {t}")),
            Self::Gone(t) => Some(format!("stopped — {t}")),
            Self::Unanswered { why, .. } => Some(format!("unanswered — {why}")),
            Self::Blocked(why) => Some(blocked::failure(why)),
        }
    }
}

/// `line` cut to 300 characters.
fn cap(line: &str) -> String {
    line.chars().take(300).collect()
}

/// The last non-empty line of `text`, plain as it reaches a terminal ([`plain`]), cut to 300
/// characters.
fn last_line(text: &str) -> Option<String> {
    plain::lines(text).rfind(|l| !l.is_empty()).map(|l| cap(&l))
}

/// The last line of an agent's reply text that says something — a code fence, a rule or a lone
/// bracket says nothing — plain as it reaches a terminal ([`plain`]), cut to 300 characters.
fn last_said(text: &str) -> Option<String> {
    let says = |l: &str| {
        !l.starts_with("```") && !l.starts_with("~~~") && l.chars().any(char::is_alphanumeric)
    };
    plain::lines(text).rfind(|l| says(l)).map(|l| cap(&l))
}

/// What a process that exited cleanly with no answer last said, for the run's summary: an opencode
/// task's stdout is its agent's reply text (`opencode run` read from its stream, a delegated child's
/// text), where its words are, its stderr only opencode's own log; another host's stdout is its own
/// stream, so its stderr (realm @nick/craft, node #858).
fn last_words(host: &Host, stderr: &str, stdout: &str) -> Option<String> {
    match host.kind {
        HostKind::OpenCode => last_said(stdout).or_else(|| last_line(stderr)),
        HostKind::Codex | HostKind::Agy | HostKind::Pi => last_line(stderr),
    }
}

/// The last lines of what a process said, as one plain line, each as a terminal leaves it
/// ([`plain::shown`]): a progress line redrawn in place by carriage returns is its last frame, so
/// its frames neither fill the cap nor push the error before them out.
fn tail(stderr: &str, stdout: &str) -> String {
    let all = format!("{stderr}\n{stdout}");
    let lines: Vec<String> = plain::shown(&all).filter(|l| !l.is_empty()).collect();
    let from = lines.len().saturating_sub(3);
    cap(&lines.get(from..).unwrap_or_default().join(" "))
}

/// `text` as one plain line ([`plain::line`]), capped at 300 characters; `None` when it is blank.
pub(super) fn one_line(text: &str) -> Option<String> {
    let one = plain::line(text);
    (!one.is_empty()).then(|| cap(&one))
}

/// What a failed exit wrote of why: its last error event's message, as the backend read it
/// (opencode's), else stderr's last line. Its stdout is not why: an event stream or a reply.
fn quit_words(errors: &[String], stderr: &str) -> Option<String> {
    errors
        .last()
        .and_then(|e| one_line(e))
        .or_else(|| last_line(stderr))
}

/// How the opencode plugin opens a failed child session's error (`integrations/opencode/plugin/
/// host.ts`, `ChildSessionFailed`): `the child session failed (<kind>)`, then `: <message>` when
/// the runtime gave one — the kind its type, then `; status <n>`, `; page` when the provider's body
/// was a page, markup first (node #923), and `; <code>` for each code the provider's body names, when the
/// runtime kept them (`child-failure.ts`; realm @nick/craft, node #639).
const CHILD_FAILED: &str = "the child session failed (";
/// How the plugin names the failure of a child tried once more alone (`review-children.ts`).
const RETRIED: &str = "(tried once more alone: ";

/// The runtime's own error in a delegated task's failure, as one line: `<kind>: <message>` — the
/// type with its status and codes after it ([`CHILD_FAILED`]), which the readers of a refusal
/// take as they take an `opencode run` event's marks — the kind alone, or the message alone where
/// the plugin had no type and nothing beside it (`unknown`). A child tried once
/// more alone is read by its last failure. The plugin's other words — a session that ended another
/// way (`outcome …`), one stopped at its deadline, a type-less error with no message — and the
/// binary's own are craft's, so `None`.
pub(crate) fn runtime_words(subtype: &str) -> Option<String> {
    let (kind, message) = child_failure(subtype)?;
    let words = match kind {
        k if k.starts_with("outcome ") => return None,
        "unknown" => message.to_owned(),
        k if message.is_empty() => k.to_owned(),
        k => format!("{k}: {message}"),
    };
    one_line(&words)
}

/// A delegated task's last failure as the opencode plugin words it ([`CHILD_FAILED`]): its kind —
/// the runtime's type, then `status <n>` and the body's codes, as the plugin put them, never the
/// message's — and its message; a child tried once more alone by its last failure. `None` for any
/// other words.
pub(crate) fn child_failure(subtype: &str) -> Option<(&str, &str)> {
    let at = subtype.rfind(CHILD_FAILED)?;
    let rest = subtype.get(at + CHILD_FAILED.len()..)?;
    let rest = match subtype.get(..at) {
        Some(before) if before.ends_with(RETRIED) => rest.strip_suffix(')').unwrap_or(rest),
        _ => rest,
    };
    let (kind, message) = rest.split_once(')')?;
    Some((kind, message.strip_prefix(": ").unwrap_or(message).trim()))
}

/// The last line the agent's process wrote in a failure `e` that is neither a quit nor a clean exit
/// with no answer: a failed exit's stderr, a delegated turn's failure; `None` where the words are
/// craft's own.
fn own_words(e: &AgentError) -> Option<String> {
    match e {
        AgentError::Exit { stderr, .. } => last_line(stderr),
        AgentError::Failed { subtype } => runtime_words(subtype),
        AgentError::Quit { .. }
        | AgentError::NoAnswer { .. }
        | AgentError::Denied { .. }
        | AgentError::Spawn { .. }
        | AgentError::Io(_)
        | AgentError::TimedOut(_)
        | AgentError::Unreadable(_)
        | AgentError::NotAnObject
        | AgentError::NoStructuredOutput
        | AgentError::NotYet { .. }
        | AgentError::HostGone(_)
        | AgentError::RateRefused(_)
        | AgentError::NotStarted => None,
    }
}

/// Whether the failure `e` stops the run: the usage limit, no login, a refusal for the account's
/// balance or quota, or a refusal for the request rate past the pace's bound.
pub(crate) fn stops(host: &Host, e: &AgentError) -> bool {
    if balance_of(host, e).is_some() || usage_cap_of(host, e).is_some() {
        return true;
    }
    match e {
        AgentError::Quit {
            stderr,
            stdout,
            errors,
            ..
        } => {
            let said = quit_text(host.kind, stderr, stdout, errors);
            usage_limit_text(&said).is_some() || host.not_logged_in(&said).is_some()
        }
        // A delegated task's failure, in the words the delegating process gave (delegate.rs).
        AgentError::Failed { subtype } => usage_limit_text(subtype).is_some(),
        AgentError::HostGone(_) | AgentError::RateRefused(_) => true,
        AgentError::Spawn { .. }
        | AgentError::Io(_)
        | AgentError::TimedOut(_)
        | AgentError::Exit { .. }
        | AgentError::Unreadable(_)
        | AgentError::NotAnObject
        | AgentError::NoStructuredOutput
        | AgentError::NotYet { .. }
        | AgentError::NoAnswer { .. }
        | AgentError::Denied { .. }
        | AgentError::NotStarted => false,
    }
}

/// A failed exit's outcome.
fn quit(
    host: &Host,
    code: Option<i32>,
    (stderr, stdout): (&str, &str),
    errors: &[String],
) -> Outcome {
    let said = quit_text(host.kind, stderr, stdout, errors);
    if let Some(limit) = usage_limit_text(&said) {
        return Outcome::Limit(limit);
    }
    if let Some(login) = host.not_logged_in(&said) {
        return Outcome::Login(login);
    }
    let code = code.map_or_else(|| "on a signal".to_owned(), |c| c.to_string());
    Outcome::Unanswered {
        why: format!("{} exited {code}: {}", host.name(), tail(stderr, stdout)),
        said: last_line(stderr),
        wrote: quit_words(errors, stderr),
    }
}

/// A task's planned outcome and any answer text waiting to be written to its answer file, so the
/// driver can append the task's completion `attempt` to the ledger before any recoverable answer
/// lands on disk (realm @nick/craft, node #954).
pub(crate) struct Planned {
    pub(crate) outcome: Outcome,
    answer: Option<String>,
}

impl Planned {
    pub(super) const fn plain(outcome: Outcome) -> Self {
        Self {
            outcome,
            answer: None,
        }
    }

    /// Writes any pending answer file to disk, turning an I/O failure into `Outcome::Unanswered`.
    pub(crate) fn write(self, task: &Task) -> Outcome {
        let Some(text) = self.answer else {
            return self.outcome;
        };
        let written = task
            .answer_file
            .parent()
            .map_or(Ok(()), craft_store::home_dir::create_dir_all)
            .and_then(|()| std::fs::write(&task.answer_file, text));
        match written {
            Ok(()) => self.outcome,
            Err(e) => Outcome::Unanswered {
                why: format!("its answer could not be written: {e}"),
                said: None,
                wrote: None,
            },
        }
    }
}

/// The outcome of `task`'s run, its answer written when it gave one.
#[cfg(test)]
pub(crate) fn outcome_of(
    task: &Task,
    reply: Result<AgentReply, AgentError>,
    host: &Host,
) -> Outcome {
    plan_outcome(task, reply, host).write(task)
}

/// Plans `task`'s outcome and any answer payload without touching `task.answer_file` yet.
pub(crate) fn plan_outcome(
    task: &Task,
    reply: Result<AgentReply, AgentError>,
    host: &Host,
) -> Planned {
    match reply {
        Ok(r) => plan_answer(&r),
        Err(AgentError::NotStarted) => Planned::plain(Outcome::NotStarted),
        // No later task can answer: the run stops as on a missing login, to be resumed (round.rs).
        Err(e @ AgentError::HostGone(_)) => Planned::plain(Outcome::Gone(e.to_string())),
        Err(AgentError::TimedOut(_)) => Planned::plain(Outcome::Abandoned),
        // Refused for the request rate past the pace's bound: the run stops on the limit's way, its
        // text naming the rate (`craft_step::stop::RATE_GIVE_UP`), never the usage limit, to be
        // resumed (realm @nick/craft, node #889).
        Err(e @ AgentError::RateRefused(_)) => Planned::plain(Outcome::Limit(e.to_string())),
        // Refused for the account's balance or quota, in the host's own words: every later task
        // meets the same, so the run stops as on the usage limit, its cause named, to be resumed
        // once the account is paid (realm @nick/craft, node #639).
        // A usage limit of opencode's own service, which resets: the usage limit's stop, in its
        // words (realm @nick/craft, node #639).
        Err(ref e) if let Some(limit) = usage_cap_of(host, e) => {
            Planned::plain(Outcome::Limit(limit))
        }
        Err(ref e) if let Some(stop) = balance_of(host, e) => Planned::plain(Outcome::Limit(stop)),
        Err(AgentError::Quit {
            code,
            stderr,
            stdout,
            errors,
            ..
        }) => Planned::plain(quit(host, code, (&stderr, &stdout), &errors)),
        Err(AgentError::Failed { subtype }) if let Some(limit) = usage_limit_text(&subtype) => {
            Planned::plain(Outcome::Limit(limit))
        }
        Err(AgentError::Denied {
            denials,
            looked,
            cwd,
            stderr,
            stdout,
            ..
        }) => refused::no_answer(
            task,
            &refused::Refusal {
                denials: &denials,
                looked,
                cwd: &cwd,
                stderr: &stderr,
                stdout: &stdout,
            },
            host,
        ),
        Err(AgentError::NoAnswer { stderr, stdout, .. }) => Planned::plain(Outcome::Unanswered {
            why: format!("{} gave no answer: {}", host.name(), tail(&stderr, &stdout)),
            said: last_words(host, &stderr, &stdout),
            // The binary is told only stderr: the reply text is not why it gave none (#666).
            wrote: last_line(&stderr),
        }),
        Err(e) => {
            let wrote = own_words(&e);
            let why = e.to_string();
            Planned::plain(Outcome::Unanswered {
                said: last_line(&why),
                why: plain::plain(&why),
                wrote,
            })
        }
    }
}

/// Why the agent of `reply` said it could not look, plain ([`blocked::reason`]): its shaped answer,
/// else its text read as JSON; `None` when it did not say so.
pub(crate) fn blocked_in(reply: &AgentReply) -> Option<String> {
    let parsed = || {
        let t = reply.text.as_deref()?;
        serde_json::from_str(t.trim()).ok()
    };
    reply
        .structured
        .clone()
        .or_else(parsed)
        .as_ref()
        .and_then(blocked::reason)
}

/// The answer to be written to the task's file: the shaped one as JSON, else the text as it stands,
/// for the binary to refuse in its own words.
pub(super) fn plan_answer(reply: &AgentReply) -> Planned {
    let text = match (&reply.structured, &reply.text) {
        (Some(v), _) => format!("{v}\n"),
        (None, Some(t)) => t.clone(),
        (None, None) => String::new(),
    };
    let outcome = match blocked_in(reply) {
        Some(why) => Outcome::Blocked(why),
        None if !reply.denials.is_empty() => {
            Outcome::AnsweredRefused(refused::refused_once(&reply.denials))
        }
        None => Outcome::Answered,
    };
    Planned {
        outcome,
        answer: Some(text),
    }
}

#[cfg(test)]
#[path = "outcome_tests.rs"]
mod tests;
