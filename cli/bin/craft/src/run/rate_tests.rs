use std::path::PathBuf;

use craft_agent::Usage;

use super::*;
use crate::run::HostKind;
use crate::run::limit::{MAX_RATE, MAX_RATE_EVENT};
use crate::run::models::thinking_table;

fn host(kind: HostKind) -> Host {
    Host {
        kind,
        models: std::iter::empty().collect(),
        thinking: thinking_table("", "--thinking").unwrap(),
        command: PathBuf::from("x"),
        agents: None,
        archived: true,
        delegate: None,
    }
}

fn quit(stderr: &str, stdout: &str, errors: &[&str]) -> Result<AgentReply, AgentError> {
    Err(AgentError::Quit {
        code: Some(1),
        stderr: stderr.into(),
        stdout: stdout.into(),
        errors: errors.iter().map(|e| (*e).to_owned()).collect(),
    })
}

fn reply(text: &str, structured: bool) -> AgentReply {
    AgentReply {
        structured: structured.then(|| serde_json::json!({"answer": "ok"})),
        text: Some(text.into()),
        usage: Usage::default(),
        cost_usd: 0.0,
        denials: Vec::new(),
        identity: None,
    }
}

fn said(outcome: &Result<AgentReply, AgentError>) -> Option<String> {
    refusal_of(&host(HostKind::Codex), outcome).map(|r| r.said)
}

#[test]
fn a_refusal_for_the_request_rate_is_read_wherever_the_host_says_it() {
    for (outcome, line) in [
        (
            quit("ERROR: unexpected status 429 Too Many Requests", "", &[]),
            "ERROR: unexpected status 429 Too Many Requests",
        ),
        (
            quit("", "", &["[1302][Rate limit reached for requests]"]),
            "[1302][Rate limit reached for requests]",
        ),
        (
            quit(
                "",
                r#"{"type":"error","error":{"type":"rate_limit_error"}}"#,
                &[],
            ),
            r#"{"type":"error","error":{"type":"rate_limit_error"}}"#,
        ),
        (
            Err(AgentError::Exit {
                code: Some(1),
                stderr: "HTTP 429".into(),
            }),
            "HTTP 429",
        ),
        (
            Err(AgentError::NoAnswer {
                stderr: "RateLimitError: slow down".into(),
                stdout: String::new(),
            }),
            "RateLimitError: slow down",
        ),
        (
            Err(AgentError::Failed {
                subtype: "the child session failed (APIError: You've hit your rate limit)".into(),
            }),
            "the child session failed (APIError: You've hit your rate limit)",
        ),
        (
            Ok(reply("Request was rate-limited, try later", false)),
            "Request was rate-limited, try later",
        ),
        (quit(r#"{"status": 429}"#, "", &[]), r#"{"status": 429}"#),
    ] {
        assert_eq!(said(&outcome).as_deref(), Some(line), "{outcome:?}");
    }
}

#[test]
fn the_line_that_says_it_is_kept_plain_and_cut() {
    let long = format!("\u{1b}[31mtoo many requests\u{1b}[0m {}", "x".repeat(300));
    let line = said(&quit(&format!("boom\n{long}"), "", &[])).unwrap();
    assert!(line.starts_with("too many requests x"), "{line}");
    assert_eq!(line.chars().count(), 200);
}

#[test]
fn the_usage_limit_a_missing_login_and_an_ordinary_failure_are_no_refusal() {
    for outcome in [
        quit(MAX_RATE, "", &[]),
        quit("", MAX_RATE_EVENT, &[]),
        quit(
            "ERROR: You've hit your usage limit. Try again in 3 hours.",
            "",
            &[],
        ),
        quit(
            "ERROR: unexpected status 401 Unauthorized: Missing bearer or basic authentication in header; rate limit",
            "",
            &[],
        ),
        quit("boom", "", &[]),
        quit("error at line 429 of main.rs", "", &[]),
        Err(AgentError::NoAnswer {
            stderr: String::new(),
            stdout: "This code has a rate limit bug.".into(),
        }),
        Err(AgentError::TimedOut(Duration::from_secs(1))),
        Err(AgentError::HostGone("rate limit".into())),
        Ok(reply(r#"{"answer": "rate limit"}"#, false)),
        Ok(reply("rate limit", true)),
        Ok(reply(
            &format!("rate limit {}", "x".repeat(SHORT_REPLY)),
            false,
        )),
    ] {
        assert_eq!(said(&outcome), None, "{outcome:?}");
    }
}

#[test]
fn the_wait_a_provider_names_is_read_in_its_unit() {
    let secs = Duration::from_secs;
    for (text, hint) in [
        ("429; Retry-After: 30", Some(secs(30))),
        (r#"{"retry_after":3600}"#, Some(secs(3600))),
        ("retry-after-ms: 1500", Some(Duration::from_millis(1500))),
        (
            "rate limited, retry after 2.5s",
            Some(Duration::from_millis(2500)),
        ),
        ("Please try again in 20 seconds.", Some(secs(20))),
        ("try again in 2 minutes", Some(secs(120))),
        ("retry in 250ms", Some(Duration::from_millis(250))),
        ("429 Too Many Requests", None),
        ("try again in a while", None),
    ] {
        assert_eq!(retry_hint(text), hint, "{text}");
    }
    let r = refusal_of(
        &host(HostKind::Pi),
        &quit("429 Too Many Requests\nRetry-After: 7", "", &[]),
    )
    .unwrap();
    assert_eq!(r.hint, Some(secs(7)));
}
