//! What an agent wrote reaches the run's answer and log plain, by every outcome that carries it:
//! the usage limit it said, why it could not look, and a delegated failure craft read as its own
//! error (realm @nick/craft, node #858).

use std::path::PathBuf;

use craft_agent::AgentReply;
use serde_json::json;

use super::super::HostKind;
use super::{AgentError, Outcome, Task, host, outcome_of, quit, quit_or};

/// An escape sequence of each kind — a title, a colour, a clear screen — around `words`.
fn dressed(words: &str) -> String {
    format!("\u{1b}]0;pwned\u{7}\u{1b}[31m{words}\u{1b}[0m\u{1b}[2J")
}

fn no_escape(text: &str) {
    assert!(
        !text.contains('\u{1b}') && !text.contains('\u{7}'),
        "{text:?}"
    );
}

#[test]
fn a_usage_limit_is_said_plain() {
    let said = dressed("You've hit your usage limit. Try again in 3 hours.");
    let want = Outcome::Limit("You've hit your usage limit. Try again in 3 hours.".into());
    assert_eq!(quit_or(HostKind::Codex, quit(&said, "", &[])), want);
    let delegated = AgentError::Failed { subtype: said };
    assert_eq!(quit_or(HostKind::OpenCode, delegated), want);
}

/// An answer the task wrote, `reply`, as its outcome.
fn answered(reply: AgentReply) -> Outcome {
    let dir = tempfile::tempdir().unwrap();
    let task = Task {
        id: "t".into(),
        label: "t".into(),
        model: "opus".into(),
        prompt_file: PathBuf::from("/p"),
        schema_file: PathBuf::from("/s"),
        answer_file: dir.path().join("answers/t.json"),
        agent_type: None,
        consumer_agent: None,
        kind: None,
        needs_skills: None,
    };
    outcome_of(&task, Ok(reply), &host(HostKind::OpenCode))
}

fn reply(structured: Option<serde_json::Value>, text: Option<String>) -> AgentReply {
    AgentReply {
        structured,
        text,
        usage: None,
        cost_usd: None,
        denials: Vec::new(),
        identity: None,
    }
}

/// The reason an agent gave for not looking is a JSON string, which decodes to real escape
/// sequences: its shaped answer and its text are each read plain, and one that said nothing but
/// escapes is the reason of an agent that said none.
#[test]
fn why_an_agent_could_not_look_is_said_plain() {
    let blocked = |what: &str| json!({"blocked": {"couldNotLook": true, "what": what}});
    let want = Outcome::Blocked("cargo-audit not installed".into());
    let what = dressed("cargo-audit  not\tinstalled");
    assert_eq!(answered(reply(Some(blocked(&what)), None)), want);
    assert_eq!(
        answered(reply(None, Some(blocked(&what).to_string()))),
        want
    );
    assert_eq!(
        answered(reply(Some(blocked(&dressed(""))), None)),
        Outcome::Blocked("the agent said it could not look".into())
    );
    let Some(line) = answered(reply(Some(blocked(&what)), None)).log_line() else {
        panic!("a blocked task logs a line")
    };
    no_escape(&line);
}

/// A failure craft reads as its own error — a delegated turn that failed another way than a child
/// session, an exit craft saw only as one — carries what the agent wrote in its words: plain.
#[test]
fn a_failure_read_as_craft_s_error_is_said_plain() {
    for e in [
        AgentError::Failed {
            subtype: dressed("the turn broke"),
        },
        AgentError::Exit {
            code: Some(2),
            stderr: dressed("segfault"),
        },
    ] {
        let o = quit_or(HostKind::OpenCode, e);
        let Outcome::Unanswered { why, .. } = &o else {
            panic!("{o:?}")
        };
        no_escape(why);
        assert!(
            why.ends_with("the turn broke)") || why.ends_with(": segfault"),
            "{why:?}"
        );
        no_escape(&o.log_line().unwrap_or_default());
    }
}

/// A progress line redrawn in place by carriage returns is its last frame, so the real error
/// before or after it is in the reason a failed exit logs, neither cut off by the cap nor pushed
/// out of the last lines by the frames.
#[test]
fn a_progress_line_redrawn_in_place_leaves_the_error_in_the_reason() {
    let why = |stderr: &str| {
        let o = quit_or(HostKind::Codex, quit(stderr, "", &[]));
        let Outcome::Unanswered { why, .. } = o else {
            panic!("{o:?}")
        };
        why
    };
    let progress: String = (0..200).map(|n| format!("{n}% done\r")).collect();
    let after = why(&format!("{progress}error: no route to the provider\n"));
    assert!(
        after.ends_with(" exited 1: error: no route to the provider"),
        "{after:?}"
    );
    let before = why("error: no route\nworking 1\rworking 2\rworking 3\n");
    assert!(
        before.ends_with(" exited 1: error: no route working 3"),
        "{before:?}"
    );
}

/// A usage limit said after a progress line redrawn in place is said alone, the frames before it
/// left out.
#[test]
fn a_usage_limit_after_a_progress_line_is_said_alone() {
    let said = "40% done\rYou've hit your usage limit. Try again in 3 hours.\n";
    assert_eq!(
        quit_or(HostKind::Codex, quit(said, "", &[])),
        Outcome::Limit("You've hit your usage limit. Try again in 3 hours.".into())
    );
}
