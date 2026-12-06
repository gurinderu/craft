use std::path::PathBuf;

use craft_agent::opencode::stream;

use super::*;
use crate::run::HostKind::{self, Codex, OpenCode, Pi};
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

fn quit(stderr: &str, stdout: &str, errors: &[String]) -> AgentError {
    AgentError::Quit {
        code: Some(1),
        stderr: stderr.into(),
        stdout: stdout.into(),
        errors: errors.to_vec(),
    }
}

/// opencode's failed run printing `event`, as its backend reads it.
fn opencode_quit(event: &str) -> AgentError {
    let errors = stream::read(event).errors;
    quit("", &errors.join("\n"), &errors)
}

fn failed(subtype: &str) -> AgentError {
    AgentError::Failed {
        subtype: subtype.into(),
    }
}

/// opencode 2.4.3's error event against a stand-in provider answering 402 with deepseek's body.
const OPENCODE_402: &str = r#"{"type":"error","timestamp":1796544485280,"sessionID":"ses_db59ab549ffegl8bTUtT1xo7Xz","error":{"type":"provider.quota","message":"Insufficient Balance","status":402,"response":{"body":"{\"error\": {\"message\": \"Insufficient Balance\", \"type\": \"insufficient_balance_error\", \"param\": null, \"code\": \"invalid_request_error\"}}"}}}"#;
/// The same against a 429 with openai's `insufficient_quota` body.
const OPENCODE_QUOTA: &str = r#"{"type":"error","timestamp":1796544489558,"sessionID":"ses_db59a9ccaffeq5caARSUfa9GJR","error":{"type":"provider.quota","message":"You exceeded your current quota, please check your plan and billing details.","status":429,"response":{"body":"{\"error\": {\"message\": \"You exceeded your current quota, please check your plan and billing details.\", \"type\": \"insufficient_quota\", \"param\": null, \"code\": \"insufficient_quota\"}}"}}}"#;
/// The same against a 500, after opencode's own retries.
const OPENCODE_500: &str = r#"{"type":"error","timestamp":1796544581067,"sessionID":"ses_db59a8b22ffe36WVqYT0gD6s3L","error":{"type":"provider.internal","message":"upstream exploded","status":500,"response":{"body":"{\"error\": {\"message\": \"upstream exploded\", \"type\": \"server_error\"}}"}}}"#;

/// codex-cli 0.172.0's last stderr lines against a stand-in provider answering 402.
const CODEX_402: &str = "ERROR: unexpected status 402 Payment Required: Insufficient Balance, url: http://127.0.0.1:18402/v1/responses";
/// The same against a 429 with openai's `insufficient_quota` code: its `QuotaExceeded`.
const CODEX_QUOTA: &str = "ERROR: Quota exceeded. Check your plan and billing details.";
/// The same against a 500, after its five reconnects.
const CODEX_500: &str =
    "ERROR: We\u{2019}re currently experiencing high demand, which may cause temporary errors.";

/// pi 1.7.0's failed final message (`errorMessage`) against the same stand-ins.
const PI_402: &str = r#"402: {"message":"Insufficient Balance","type":"insufficient_balance_error","param":null,"code":"invalid_request_error"}"#;
const PI_QUOTA: &str = r#"429: {"message":"You exceeded your current quota, please check your plan and billing details.","type":"insufficient_quota","param":null,"code":"insufficient_quota"}"#;
const PI_500: &str = r#"500: {"message":"upstream exploded","type":"server_error"}"#;

/// Codex's stderr on a failed exit: its own progress — the agent's commands and their output,
/// quoting the repository — before its own error lines.
fn codex_progress(own: &str) -> String {
    format!(
        "OpenAI Codex v0.172.0\n--------\nuser\nreview the diff\nexec\nrg -n 'balance' src in /repo succeeded:\nsrc/pay.rs:12:// on 402 Payment Required: Insufficient Balance, insufficient_quota\nthinking\nThe billing path says credit balance is too low.\nERROR: Reconnecting... 1/5\n{own}"
    )
}

fn stop(kind: HostKind, e: &AgentError) -> Option<String> {
    balance_of(&host(kind), e)
}

fn said(line: &str) -> String {
    format!("{BALANCE}{line}")
}

#[test]
fn a_refusal_for_the_balance_or_quota_is_read_from_the_host_s_own_words() {
    let marked = |words: &str, marks: &str| format!("{words} ({marks})");
    for (kind, e, line) in [
        (
            OpenCode,
            opencode_quit(OPENCODE_402),
            marked("Insufficient Balance", "status 402; provider.quota"),
        ),
        (
            OpenCode,
            opencode_quit(OPENCODE_QUOTA),
            marked(
                "You exceeded your current quota, please check your plan and billing details.",
                "status 429; provider.quota",
            ),
        ),
        (
            OpenCode,
            failed(
                "the child session failed (provider.quota): Insufficient Balance (request_id: a18fed57-174d-4a39-9e4e-32b69cf6e4e3)",
            ),
            "provider.quota: Insufficient Balance (request_id: a18fed57-174d-4a39-9e4e-32b69cf6e4e3)"
                .into(),
        ),
        (
            Codex,
            quit(&codex_progress(&format!("{CODEX_402}\n{CODEX_402}")), "", &[]),
            CODEX_402.into(),
        ),
        (
            Codex,
            quit(&codex_progress(CODEX_QUOTA), "", &[]),
            CODEX_QUOTA.into(),
        ),
        (Pi, quit("", PI_402, &[PI_402.into()]), PI_402.into()),
        (Pi, quit("", PI_QUOTA, &[PI_QUOTA.into()]), PI_QUOTA.into()),
        (
            Pi,
            quit("Your credit balance is too low to access the API.", "", &[]),
            "Your credit balance is too low to access the API.".into(),
        ),
    ] {
        assert_eq!(stop(kind, &e), Some(said(&line)), "{kind:?} {e:?}");
    }
}

#[test]
fn the_same_words_in_the_agent_s_text_or_a_tool_s_output_stop_nothing() {
    let quoting = "src/pay.rs: Insufficient Balance (402 Payment Required), insufficient_quota";
    let stream = format!(
        "{}\n{}",
        r#"{"type":"tool_use","part":{"state":{"status":"completed","output":"src/pay.rs: Insufficient Balance (402 Payment Required)"}}}"#,
        r#"{"type":"text","part":{"text":"The code says your credit balance is too low."}}"#
    );
    for (kind, e) in [
        (
            Codex,
            quit(
                &codex_progress("ERROR: stream disconnected before completion"),
                "",
                &[],
            ),
        ),
        (
            Codex,
            AgentError::NoAnswer {
                stderr: codex_progress(""),
                stdout: String::new(),
            },
        ),
        // A repository's own `ERROR:` line in a command's output is not one of Codex's shapes.
        (
            Codex,
            quit(&codex_progress("ERROR: Insufficient Balance"), "", &[]),
        ),
        (OpenCode, quit("", &stream, &[])),
        (OpenCode, quit("", &stream, &["boom".into()])),
        (
            OpenCode,
            AgentError::NoAnswer {
                stderr: String::new(),
                stdout: quoting.into(),
            },
        ),
        (Pi, quit("", quoting, &[])),
        (
            Pi,
            AgentError::NoAnswer {
                stderr: String::new(),
                stdout: quoting.into(),
            },
        ),
        (
            OpenCode,
            failed("the child session failed (outcome cancelled): Insufficient Balance"),
        ),
        (
            Pi,
            AgentError::Exit {
                code: Some(1),
                stderr: quoting.into(),
            },
        ),
    ] {
        assert_eq!(stop(kind, &e), None, "{kind:?} {e:?}");
    }
}

#[test]
fn the_usage_limit_and_a_missing_login_are_read_before_it() {
    // The account's usage limit, which opencode names a quota too: the usage limit's own stop.
    let limit = r#"{"type":"error","error":{"type":"provider.quota","message":"[1308][Usage limit reached for 5 hour. Your limit will reset at 2026-11-25 20:00:00]","status":429}}"#;
    assert_eq!(stop(OpenCode, &opencode_quit(limit)), None);
    assert_eq!(
        stop(
            Codex,
            &quit(&format!("{CODEX_QUOTA}\nNot logged in"), "", &[])
        ),
        None
    );
    assert_eq!(
        stop(
            Pi,
            &quit("", "You've hit your usage limit", &[PI_402.into()])
        ),
        None
    );
}

#[test]
fn another_provider_error_is_named_as_the_host_reported_it() {
    for (kind, e, line) in [
        (OpenCode, opencode_quit(OPENCODE_500), "upstream exploded"),
        (
            OpenCode,
            failed("the child session failed (provider.internal): upstream exploded"),
            "provider.internal: upstream exploded",
        ),
        (
            Codex,
            quit(
                &codex_progress(&format!("{CODEX_500}\n{CODEX_500}")),
                "",
                &[],
            ),
            CODEX_500,
        ),
        (Pi, quit("", PI_500, &[PI_500.into()]), PI_500),
    ] {
        assert_eq!(
            reported(&host(kind), &e).as_deref(),
            Some(line),
            "{kind:?} {e:?}"
        );
    }
}

#[test]
fn what_the_host_did_not_report_is_no_provider_error() {
    for (kind, e) in [
        // Codex's last word is the agent's, not its own error line.
        (
            Codex,
            quit(&codex_progress("thinking\nthe tests pass"), "", &[]),
        ),
        (
            Codex,
            AgentError::NoAnswer {
                stderr: codex_progress("thinking"),
                stdout: String::new(),
            },
        ),
        (
            OpenCode,
            AgentError::NoAnswer {
                stderr: "loading plugins".into(),
                stdout: "ERROR: upstream exploded".into(),
            },
        ),
        (Pi, quit("", "the agent's final text", &[])),
        (OpenCode, failed("stopped")),
        (
            OpenCode,
            AgentError::TimedOut(std::time::Duration::from_secs(1)),
        ),
    ] {
        assert_eq!(reported(&host(kind), &e), None, "{kind:?} {e:?}");
    }
}
