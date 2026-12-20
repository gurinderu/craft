use std::path::PathBuf;
use std::time::Duration;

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
        delegate: None,
        opencode_server: None,
        identity: crate::run::identity::Identity::default(),
        derived_models: Vec::new(),
    }
}

fn quit(stderr: &str, stdout: &str, errors: &[&str]) -> Result<AgentReply, AgentError> {
    Err(AgentError::Quit {
        code: Some(1),
        stderr: stderr.into(),
        stdout: stdout.into(),
        errors: errors.iter().map(|e| (*e).to_owned()).collect(),
        marks: Vec::new(),
        spent: Box::default(),
    })
}

fn no_answer(stderr: &str, stdout: &str) -> Result<AgentReply, AgentError> {
    Err(AgentError::NoAnswer {
        stderr: stderr.into(),
        stdout: stdout.into(),
        spent: craft_agent::Spent::default(),
    })
}

fn failed(subtype: &str) -> Result<AgentReply, AgentError> {
    Err(AgentError::Failed {
        subtype: subtype.into(),
    })
}

fn reply(text: &str, structured: bool) -> AgentReply {
    AgentReply {
        structured: structured.then(|| serde_json::json!({"answer": "ok"})),
        text: Some(text.into()),
        usage: None,
        cost_usd: None,
        denials: Vec::new(),
        identity: None,
    }
}

fn said(kind: HostKind, outcome: &Result<AgentReply, AgentError>) -> Option<String> {
    refusal_of(&host(kind), outcome).map(|r| r.said)
}

/// Codex's refusal in the stream after its retries, its `RateLimitExceeded` with the provider's
/// message (codex-cli 0.172.0's own test of it).
const CODEX_STREAM: &str = "ERROR: rate limit exceeded: Rate limit reached for gpt-5.1 in organization org-AAA on tokens per min (TPM): Limit 30000, Used 22999, Requested 12528. Please try again in 11.054s. Visit https://platform.openai.com/account/rate-limits to learn more.";

/// Codex's stderr on a failed exit: its own progress — the agent's commands and their output,
/// quoting the repository — before its own error line.
fn codex_progress(own: &str) -> String {
    format!(
        "OpenAI Codex v0.172.0\n--------\nuser\nreview the diff\nexec\nrg -n 'rate' src in /repo succeeded:\nsrc/net.rs:12:// back off on a rate limit: 429 Too Many Requests\nthinking\nThe retry path handles rate limits.\n{own}"
    )
}

#[test]
fn a_refusal_for_the_request_rate_is_read_from_the_host_s_own_words() {
    use HostKind::{Codex, OpenCode, Pi};
    let codex = "ERROR: exceeded retry limit, last status: 429 Too Many Requests";
    for (kind, outcome, line) in [
        (Codex, quit(&codex_progress(codex), "", &[]), codex),
        (
            Codex,
            quit(
                "[2026-01-01T00:00:00] ERROR: unexpected status 429 Too Many Requests: slow down",
                "",
                &[],
            ),
            "[2026-01-01T00:00:00] ERROR: unexpected status 429 Too Many Requests: slow down",
        ),
        (Codex, no_answer(&codex_progress(codex), ""), codex),
        (
            OpenCode,
            quit(
                "",
                "Rate limit reached for requests",
                &["Rate limit reached for requests"],
            ),
            "Rate limit reached for requests",
        ),
        (
            OpenCode,
            failed(
                "the child session failed (provider.rate-limit): Rate limit reached for requests",
            ),
            "provider.rate-limit: Rate limit reached for requests",
        ),
        (
            // An opencode error event whose words say no rate, its 429 said after them
            // (`craft_agent::opencode`).
            OpenCode,
            quit(
                "",
                "Provider returned error (status 429)",
                &["Provider returned error (status 429)"],
            ),
            "Provider returned error (status 429)",
        ),
        (
            Pi,
            // pi's failed final message: its words and its error event both (`craft_agent::pi`).
            quit("", "429 Too Many Requests", &["429 Too Many Requests"]),
            "429 Too Many Requests",
        ),
        (
            Pi,
            no_answer("RateLimitError: slow down", ""),
            "RateLimitError: slow down",
        ),
        (
            Pi,
            quit(r#"{"status": 429}"#, "", &[]),
            r#"{"status": 429}"#,
        ),
        (Pi, quit("rate_limit_error", "", &[]), "rate_limit_error"),
        (
            Pi,
            quit("You've hit your rate limit", "", &[]),
            "You've hit your rate limit",
        ),
    ] {
        assert_eq!(
            said(kind, &outcome).as_deref(),
            Some(line),
            "{kind:?} {outcome:?}"
        );
    }
}

#[test]
fn an_error_exit_whose_output_quotes_the_repository_is_an_ordinary_failure() {
    use HostKind::{Codex, OpenCode, Pi};
    // The agent's commands, their output and its prose say "rate limit", "429" and "too many
    // requests" of the code under review; the host's own error is something else.
    let event_stream = concat!(
        r#"{"type":"tool_use","part":{"state":{"output":"src/net.rs:12:// back off on a rate limit (429 Too Many Requests)"}}}"#,
        "\n",
        r#"{"type":"text","part":{"text":"The rate limiter retries on 429."}}"#
    );
    for (kind, outcome) in [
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
            quit(&codex_progress(""), "The rate limit code returns 429.", &[]),
        ),
        (Codex, no_answer(&codex_progress(""), "")),
        // A repository's own `ERROR:` lines in a command's output: not one of Codex's shapes.
        (
            Codex,
            quit(
                &codex_progress(
                    "exec\ncat logs/up.txt succeeded:\nERROR: upstream returned 429\nERROR: rate limit hit, try again in 2s",
                ),
                "",
                &[],
            ),
        ),
        // pi's non-zero exit with no failure event: its words fall back to the agent's final
        // text, which is no error event.
        (
            Pi,
            quit("", "the limiter returns 429 too many requests", &[]),
        ),
        (OpenCode, quit("", event_stream, &[])),
        (OpenCode, quit("", "boom", &["boom"])),
        (OpenCode, no_answer("", "This code has a rate limit bug.")),
        (Pi, no_answer("", "This code has a rate limit bug.")),
        (
            OpenCode,
            failed("the child session failed (outcome cancelled): rate limit"),
        ),
    ] {
        assert_eq!(said(kind, &outcome), None, "{kind:?} {outcome:?}");
    }
}

#[test]
fn the_line_that_says_it_is_kept_plain_and_cut() {
    let long = format!("\u{1b}[31mtoo many requests\u{1b}[0m {}", "x".repeat(300));
    let line = said(HostKind::Pi, &quit(&format!("boom\n{long}"), "", &[])).unwrap();
    assert!(line.starts_with("too many requests x"), "{line}");
    assert_eq!(line.chars().count(), 200);
}

#[test]
fn the_usage_limit_a_missing_login_and_an_answer_are_no_refusal() {
    use HostKind::{Codex, OpenCode, Pi};
    for (kind, outcome) in [
        (Pi, quit(MAX_RATE, "", &[])),
        (OpenCode, quit("", MAX_RATE_EVENT, &[MAX_RATE])),
        // Said beside the host's own rate words: the limit's stop reads every stream.
        (
            Codex,
            quit(
                "ERROR: exceeded retry limit, last status: 429 Too Many Requests",
                "You've hit your usage limit. Try again in 3 hours.",
                &[],
            ),
        ),
        // A missing login beside the host's own rate words: the login stops the run, so it is no
        // refusal — the words alone would be one.
        (
            Codex,
            quit(
                "ERROR: exceeded retry limit, last status: 429 Too Many Requests\nNot logged in",
                "",
                &[],
            ),
        ),
        (
            Pi,
            quit(
                "429 Too Many Requests\nNo API key found for openai",
                "",
                &[],
            ),
        ),
        (
            OpenCode,
            failed(
                "the child session failed (APIError): rate limit hit. You've hit your usage limit · resets 5pm",
            ),
        ),
        (Pi, quit("boom", "", &[])),
        (Pi, quit("error at line 429 of main.rs", "", &[])),
        (Pi, Err(AgentError::TimedOut(Duration::from_secs(1)))),
        (Pi, Err(AgentError::HostGone("rate limit".into()))),
        (
            Pi,
            Err(AgentError::Exit {
                code: Some(1),
                stderr: "429 Too Many Requests".into(),
            }),
        ),
        (Pi, Ok(reply("rate limit", false))),
        (OpenCode, Ok(reply("429 Too Many Requests", true))),
    ] {
        assert_eq!(said(kind, &outcome), None, "{kind:?} {outcome:?}");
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
        ("Please try again in 1m30s.", Some(secs(90))),
        ("try again in 6m0s", Some(secs(360))),
        (
            "try again in 1h2m3.5s",
            Some(Duration::from_millis(3_723_500)),
        ),
        ("try again in 2h", Some(secs(7200))),
        ("try again in 20s", Some(secs(20))),
        ("Please try again in 1m 30s.", Some(secs(90))),
        ("try again in 1 minute 30 seconds", Some(secs(90))),
        ("try again in 28 ms", Some(Duration::from_millis(28))),
        ("try again in 2 minutes", Some(secs(120))),
        // A bare "retry in" first does not hide the wait named after it.
        (
            "retry in a moment; the provider asks: try again in 1m30s",
            Some(secs(90)),
        ),
        ("429 Too Many Requests", None),
        ("try again in a while", None),
    ] {
        assert_eq!(retry_hint(text), hint, "{text}");
    }
    // Milliseconds past any wait leave the seconds beside them to say it.
    let huge = format!("retry-after-ms: {}; Retry-After: 7", "9".repeat(400));
    assert_eq!(retry_hint(&huge), Some(secs(7)));
    let r = refusal_of(
        &host(HostKind::Pi),
        &quit("429 Too Many Requests\nRetry-After: 7", "", &[]),
    )
    .unwrap();
    assert_eq!(r.hint, Some(secs(7)));
    // Codex's refusal in the stream: its line cut to 200 characters, the wait read from it whole.
    let r = refusal_of(
        &host(HostKind::Codex),
        &quit(&codex_progress(CODEX_STREAM), "", &[]),
    )
    .unwrap();
    let cut: String = CODEX_STREAM.chars().take(200).collect();
    assert_eq!((r.said, r.hint), (cut, Some(Duration::from_millis(11_054))));
    // opencode's refusal with the wait it carried apart from its words (`craft_agent::opencode`).
    let said = "Rate limit reached for requests (status 429; retry-after-ms: 30000)";
    let r = refusal_of(&host(HostKind::OpenCode), &quit("", said, &[said])).unwrap();
    assert_eq!((r.said.as_str(), r.hint), (said, Some(secs(30))));
    let said = "slow down (status 429; retry-after: 12)";
    let r = refusal_of(&host(HostKind::OpenCode), &quit("", said, &[said])).unwrap();
    assert_eq!(r.hint, Some(secs(12)));
}

#[test]
fn opencode_s_own_429_is_read_by_its_mark_whatever_its_words_say() {
    // The mark itself, as opencode's reader writes it, alone and beside a wait.
    let mark = craft_agent::opencode::stream::STATUS_429;
    let rate_text = |text: &str| provider_line(HostKind::OpenCode, text, &RATE);
    assert!(rate_text(&format!("x ({mark})")).is_some());
    assert!(rate_text(&format!("x ({mark}; retry-after-ms: 9)")).is_some());
    // Each event through opencode's own reader (`craft_agent::opencode::stream`), so the mark it
    // writes and the one read here are held together.
    let cases = [
        (r#"{"message":"(429)","status":429}"#, true),
        (r#"{"message":"HTTP/1.1 429","status":429}"#, true),
        (r#"{"message":"429","status":429}"#, true),
        (r#"{"message":"upstream returned 429","status":429}"#, true),
        (r#"{"message":"got 429 from upstream","status":429}"#, true),
        (r#"{"message":"took 1.429 s","status":429}"#, true),
        (
            r#"{"data":{"message":"took 1.429 s","statusCode":429}}"#,
            true,
        ),
        (r#"{"message":"took 1.429 s"}"#, false),
        (r#"{"message":"upstream returned 429"}"#, false),
        (
            r#"{"message":"Provider returned error","status":500}"#,
            false,
        ),
    ];
    for (error, refused) in cases {
        let event = format!(r#"{{"type":"error","error":{error}}}"#);
        let read = craft_agent::opencode::stream::read(&event);
        let outcome = Err(AgentError::Quit {
            code: Some(1),
            stderr: String::new(),
            stdout: read.errors.join("\n"),
            errors: read.errors.clone(),
            marks: read.marks,
            spent: Box::default(),
        });
        assert_eq!(
            refusal_of(&host(HostKind::OpenCode), &outcome).is_some(),
            refused,
            "{error} → {:?}",
            read.errors
        );
    }
}

#[test]
fn a_refusal_for_the_balance_or_quota_is_no_refusal_for_the_rate_whatever_its_status() {
    // opencode 2.4.3's event for a 429 with OpenAI's `insufficient_quota`, read by its backend:
    // marked a 429 and the body's balance code both — the balance's stop wins (realm @nick/craft,
    // node #639). Without the code it is a per-minute quota's 429, paced (`provider_tests.rs`).
    let event = r#"{"type":"error","error":{"type":"provider.quota","message":"You exceeded your current quota, please check your plan and billing details.","status":429,"response":{"body":"{\"error\": {\"type\": \"insufficient_quota\", \"code\": \"insufficient_quota\"}}"}}}"#;
    let read = craft_agent::opencode::stream::read(event);
    assert!(read.errors[0].contains("status 429"), "{:?}", read.errors);
    let outcome = Err(AgentError::Quit {
        code: Some(1),
        stderr: String::new(),
        stdout: read.errors.join("\n"),
        errors: read.errors,
        marks: read.marks,
        spent: Box::default(),
    });
    assert_eq!(said(HostKind::OpenCode, &outcome), None);
    // Codex's 429 for the same: its own `QuotaExceeded`, one of its provider error shapes.
    assert_eq!(
        said(
            HostKind::Codex,
            &quit(
                "ERROR: Quota exceeded. Check your plan and billing details.\nERROR: exceeded retry limit, last status: 429 Too Many Requests",
                "",
                &[]
            )
        ),
        None
    );
    // pi's failed final message for it.
    let pi = r#"429: {"message":"You exceeded your current quota, please check your plan and billing details.","type":"insufficient_quota","code":"insufficient_quota"}"#;
    assert_eq!(said(HostKind::Pi, &quit("", pi, &[pi])), None);
    // A refusal for the rate alone still is one (realm @nick/craft, node #889).
    let rate = "ERROR: exceeded retry limit, last status: 429 Too Many Requests";
    assert_eq!(
        said(HostKind::Codex, &quit(rate, "", &[])).as_deref(),
        Some(rate)
    );
}

#[test]
fn agy_masks_colon_qualified_model_names_without_swallowing_outer_refusals() {
    let selection = r#"invalid model selection (--model "vendor:rate_limit" --effort ""): model vendor:rate_limit is not recognized as a known model or custom model in settings"#;
    assert_eq!(said(HostKind::Agy, &quit("", "", &[selection])), None);
    assert_eq!(
        said(
            HostKind::Agy,
            &quit("", "", &["403: model <vendor:rate_limit> is unavailable"])
        ),
        None
    );
    let rate = "rate limit for model <vendor:retry-after-42>: retry-after: 7";
    let refusal = refusal_of(&host(HostKind::Agy), &quit(rate, "", &[])).unwrap();
    assert_eq!(refusal.said, rate);
    assert_eq!(refusal.hint, Some(Duration::from_secs(7)));
    let trailing = "403: model <vendor:rate_limit>: too many requests";
    assert_eq!(
        said(HostKind::Agy, &quit("", "", &[trailing])).as_deref(),
        Some(trailing)
    );
}
