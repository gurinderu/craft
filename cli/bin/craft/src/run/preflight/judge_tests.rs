use std::path::PathBuf;
use std::time::Duration;

use craft_agent::opencode::stream;
use craft_agent::{AgentReply, Spent};

use super::*;
use crate::run::HostKind::{self, Codex, OpenCode, Pi};

/// `opencode run --format json --agent review-task` 2.4.3's error events, as it printed them: the
/// host's default model, `fluence/deepseek/deepseek-v4-pro`, refused by the routing profile's price
/// cap, then `fluence/default`, a model the provider has no route for (both observed).
pub(super) const REFUSED: &str = include_str!("fixtures/refused-2.4.3.jsonl");

pub(super) fn host(kind: HostKind) -> Host {
    Host {
        kind,
        models: std::iter::empty().collect(),
        thinking: std::iter::empty().collect(),
        command: PathBuf::from("x"),
        agents: None,
        delegate: None,
    }
}

pub(super) fn quit(stderr: &str, errors: &[String]) -> Result<AgentReply, AgentError> {
    Err(AgentError::Quit {
        code: Some(1),
        stderr: stderr.into(),
        stdout: errors.join("\n"),
        errors: errors.to_vec(),
        spent: Box::default(),
    })
}

/// opencode's failed run on the one event `printed`, as its backend reads it, with its marks.
pub(super) fn opencode_said(printed: &str) -> (Result<AgentReply, AgentError>, Vec<stream::Marks>) {
    let read = stream::read(printed);
    (quit("", &read.errors), read.marks)
}

/// What the probe of one opencode event `printed` came to on `h`.
fn opencode_judged(h: &Host, printed: &str) -> Judged {
    let (outcome, marks) = opencode_said(printed);
    judged(h, &outcome, &marks)
}

#[test]
fn agy_invalid_model_selection_stops_the_run_before_dispatch() {
    let message = "invalid model selection (--model \"absent\" --effort \"\"): model absent is not recognized as a known model or custom model in settings\nAvailable models:\n  Gemini";
    let answer = quit("", &[message.to_owned()]);
    assert!(refused(&judged(&host(HostKind::Agy), &answer, &[])).contains("absent"));
    assert!(matches!(judged(&host(Pi), &answer, &[]), Judged::Noted(_)));
}

#[test]
fn agy_classifies_rate_as_said_balance_as_limit_and_server_error_as_noted() {
    let h = host(HostKind::Agy);
    let probe = |error: &str| judged(&h, &quit("", &[error.to_owned()]), &[]);
    assert!(matches!(probe("429 Too Many Requests"), Judged::Said(_)));
    assert!(matches!(
        probe("402: Insufficient Balance"),
        Judged::Limit(_)
    ));
    assert!(matches!(probe("503: unavailable"), Judged::Noted(_)));
    assert!(matches!(probe("4020 Payment Required"), Judged::Noted(_)));
    assert!(matches!(probe("402 Payment Required"), Judged::Limit(_)));
}

#[test]
fn agy_no_answer_notes_only_the_plain_bounded_backend_diagnostic() {
    let probe = |stderr: String| {
        let error = AgentError::NoAnswer {
            stderr,
            stdout: "private tool output".into(),
            spent: Spent::default(),
        };
        judged(&host(HostKind::Agy), &Err(error), &[])
    };
    assert_eq!(
        probe("\x1b[31minvalid agy event\x1b[0m\n".into()),
        Judged::Noted("invalid agy event".into())
    );
    assert_eq!(probe("x".repeat(301)), Judged::Noted("x".repeat(300)));
    assert_eq!(probe(" ".into()), Judged::Noted("no reply".into()));
}

#[test]
fn a_count_of_402_does_not_override_a_rate_refusal() {
    let printed = r#"{"type":"error","error":{"type":"provider.quota","message":"402 requests in the last minute","status":429}}"#;
    assert!(matches!(
        opencode_judged(&host(OpenCode), printed),
        Judged::Said(_)
    ));
    for kind in [HostKind::Agy, Pi] {
        let h = host(kind);
        for text in [
            "429 Too Many Requests\n402 requests last minute",
            "402 requests in the last minute; rate limit exceeded",
            "402 requests last minute\n429 Too Many Requests",
            "429: slow down\n402 requests in the last minute",
        ] {
            for rate in [quit("", &[text.into()]), quit(text, &[])] {
                assert!(
                    matches!(judged(&h, &rate, &[]), Judged::Said(_)),
                    "{kind:?}: {rate:?}"
                );
                assert!(refusal_of(&h, &rate).is_some());
            }
        }
    }
}

#[test]
fn pi_and_agy_do_not_read_counts_as_statuses() {
    for count in [
        "402 requests",
        "403 requests processed",
        "429 tokens",
        "402.3 ms",
        "402 unauthorized requests",
        "402 failed requests",
    ] {
        for kind in [HostKind::Agy, Pi] {
            for answer in [quit("", &[count.into()]), quit(count, &[])] {
                assert!(
                    matches!(judged(&host(kind), &answer, &[]), Judged::Noted(_)),
                    "{kind:?}: {answer:?}"
                );
            }
        }
    }
}

#[test]
fn pi_and_agy_read_an_independent_status_on_stderr_beside_a_failed_message() {
    let message = ["upstream failure".into()];
    for kind in [HostKind::Agy, Pi] {
        let h = host(kind);
        for stderr in [
            "402",
            "402 Payment Required",
            "loading plugins\n402: payment required",
            "429: slow down\n402 Payment Required",
        ] {
            for answer in [quit(stderr, &message), quit(stderr, &[])] {
                assert!(
                    matches!(judged(&h, &answer, &[]), Judged::Limit(line) if line.contains("balance or quota: 402")),
                    "{kind:?}: {answer:?}"
                );
                assert!(refusal_of(&h, &answer).is_none());
            }
        }
        let rate = quit("429: slow down\nRetry-After: 7", &message);
        assert!(matches!(judged(&h, &rate, &[]), Judged::Said(_)));
        assert_eq!(
            refusal_of(&h, &rate).and_then(|r| r.hint),
            Some(Duration::from_secs(7))
        );
    }
}

#[test]
fn pi_keeps_its_plain_model_refusals_and_explicit_balance_lines() {
    let h = host(Pi);
    let probe = |message: &str| judged(&h, &quit("", &[message.to_owned()]), &[]);
    assert!(matches!(probe("404 model not found"), Judged::Refused(_)));
    assert!(matches!(probe("403 access denied"), Judged::Refused(_)));
    assert!(matches!(
        probe("403 The model is disabled for this user"),
        Judged::Refused(_)
    ));
    assert!(matches!(probe("402 Payment Required"), Judged::Limit(_)));
    assert!(matches!(probe("429: slow down"), Judged::Said(_)));
    assert!(matches!(
        probe("upstream failure\n402: payment required"),
        Judged::Limit(_)
    ));
}

#[test]
fn agy_does_not_read_login_or_account_markers_from_a_proxy_body() {
    let h = host(HostKind::Agy);
    let page = ["403: <body>Authentication required</body>".to_string()];
    assert!(matches!(
        judged(&h, &quit("", &page), &[]),
        Judged::Noted(_)
    ));
    assert!(matches!(
        judged(&h, &quit("authentication failed or timed out", &page), &[]),
        Judged::Refused(_)
    ));
    assert!(matches!(
        judged(&h, &quit("Insufficient Balance", &page), &[]),
        Judged::Limit(_)
    ));
    assert!(matches!(
        judged(&h, &quit("429: slow down", &page), &[]),
        Judged::Said(line) if line.contains("429: slow down")
    ));
    let page = ["403: <body>Insufficient Balance</body>".to_string()];
    assert!(matches!(
        judged(&h, &quit("", &page), &[]),
        Judged::Noted(_)
    ));
}

#[test]
fn agy_leading_markup_after_a_status_leaves_the_model_unchecked() {
    let h = host(HostKind::Agy);
    let probe = |error: &str| judged(&h, &quit("", &[error.to_owned()]), &[]);
    for error in [
        "403: <body>gateway denied the request</body>",
        "403 \n <h1>Denied</h1>",
        "403:<title>Forbidden</title>",
        "403<gateway/>",
        "403 Forbidden: <html>denied</html>",
        "403 Forbidden: <body>gateway denied the request</body>",
        "403: \u{feff}<head>Denied</head>",
        "403 Forbidden <body>Authentication required</body>",
        " 403: <body>Insufficient Balance</body>",
        "\u{feff} 402 Payment Required <html>denied</html>",
        "403 Forbidden <body>429 Too Many Requests</body>",
        "429 Too Many Requests: <body>private-marker</body>",
        "502 Bad Gateway <html>Authentication required</html>",
        "403: Forbidden: <body>Insufficient Balance</body>",
        "403 Access Denied: <body>Authentication required</body>",
        "403 Forbidden\n<body>Authentication required</body>",
    ] {
        assert_eq!(
            probe(error),
            Judged::Noted("a proxy returned a page".into()),
            "{error}"
        );
    }
    assert!(matches!(
        probe("403: model <x> is unavailable"),
        Judged::Refused(_)
    ));
    assert!(matches!(
        probe("403 Forbidden for model <x>"),
        Judged::Refused(_)
    ));
    assert!(matches!(
        judged(&host(Pi), &quit("", &["403: <gateway/>".into()]), &[]),
        Judged::Refused(_)
    ));
}

fn refused(j: &Judged) -> &str {
    let Judged::Refused(w) = j else {
        panic!("not refused: {j:?}")
    };
    w
}

#[test]
fn a_reply_with_or_without_an_answer_is_a_model_that_answers() {
    let reply = AgentReply {
        structured: None,
        text: Some("OK".into()),
        usage: None,
        cost_usd: None,
        denials: Vec::new(),
        identity: None,
    };
    for kind in [Codex, Pi, OpenCode] {
        assert_eq!(judged(&host(kind), &Ok(reply.clone()), &[]), Judged::Fine);
        assert_eq!(
            judged(
                &host(kind),
                &Err(AgentError::NoAnswer {
                    stderr: String::new(),
                    stdout: "OK".into(),
                    spent: Spent::default()
                }),
                &[]
            ),
            Judged::Fine
        );
    }
}

#[test]
fn a_price_cap_and_an_unknown_model_are_refused_in_the_provider_s_words() {
    let [cap, route] = REFUSED.lines().collect::<Vec<_>>()[..] else {
        panic!("two events")
    };
    let h = host(OpenCode);
    let cap = opencode_judged(&h, cap);
    assert!(
        refused(&cap).contains("No route fits your profile's price cap"),
        "{cap:?}"
    );
    assert_eq!(
        refused(&opencode_judged(&h, route)),
        "Model unavailable: fluence/default (provider.no-route)"
    );
}

#[test]
fn codex_and_pi_s_own_error_line_names_an_unknown_model() {
    let codex = quit(
        "hook: SessionStart Failed\nERROR: The 'nosuch' model is not supported when using Codex with a ChatGPT account.",
        &[],
    );
    assert_eq!(
        refused(&judged(&host(Codex), &codex, &[])),
        "ERROR: The 'nosuch' model is not supported when using Codex with a ChatGPT account."
    );
    let pi = quit(
        "Error: Model \"nosuch/x\" not found. Use --list-models to see available models.",
        &[],
    );
    assert!(
        refused(&judged(&host(Pi), &pi, &[])).starts_with("Error: Model \"nosuch/x\" not found.")
    );
    // Another line on stderr names nothing: the model is left unchecked, never refused.
    let other = quit("boom", &[]);
    assert!(matches!(
        judged(&host(Codex), &other, &[]),
        Judged::Noted(_)
    ));
}

#[test]
fn an_own_error_line_that_names_no_model_or_a_lost_way_leaves_it_unchecked() {
    for stderr in [
        "ERROR: stream disconnected before completion: error sending request",
        "ERROR: Reconnecting... 1/5",
        "ERROR: the sandbox could not start",
    ] {
        assert!(
            matches!(
                judged(&host(Codex), &quit(stderr, &[]), &[]),
                Judged::Noted(_)
            ),
            "{stderr}"
        );
    }
    let child = Err(AgentError::Failed {
        subtype: "the child session failed (unknown): fetch failed: socket hang up".into(),
    });
    assert!(matches!(
        judged(&host(OpenCode), &child, &[]),
        Judged::Noted(_)
    ));
    let pi = quit("", &["Connection error: network is unreachable".to_owned()]);
    assert!(matches!(judged(&host(Pi), &pi, &[]), Judged::Noted(_)));
}

#[test]
fn a_balance_a_usage_limit_and_a_cap_of_opencode_s_service_stop_as_a_limit_does() {
    let balance = quit(
        "ERROR: unexpected status 402 Payment Required: Insufficient Balance, url: http://x/v1/responses",
        &[],
    );
    let Judged::Limit(text) = judged(&host(Codex), &balance, &[]) else {
        panic!("not a limit")
    };
    assert!(text.starts_with(crate::run::provider::BALANCE), "{text}");
    let limit = quit(
        "ERROR: You've hit your usage limit. Try again in 3 hours.",
        &[],
    );
    assert!(matches!(
        judged(&host(Codex), &limit, &[]),
        Judged::Limit(_)
    ));
    let cap = r#"{"type":"error","error":{"type":"provider.budget-limit","message":"Workspace usage limit reached.","status":429}}"#;
    assert!(matches!(
        opencode_judged(&host(OpenCode), cap),
        Judged::Limit(_)
    ));
}

#[test]
fn a_missing_login_is_refused_and_a_delegating_process_gone_is_said_gone() {
    let login = quit(
        "ERROR: unexpected status 401 Unauthorized: Missing bearer or basic authentication in header, url: x",
        &[],
    );
    assert!(refused(&judged(&host(Codex), &login, &[])).starts_with("Codex is not logged in"));
    let gone = Err(AgentError::HostGone("its input to craft ended".into()));
    assert_eq!(
        judged(&host(OpenCode), &gone, &[]),
        Judged::Gone(
            "the process that runs the tasks stopped answering: its input to craft ended".into()
        ),
        "a lost delegating process is no refusal of the model"
    );
}

#[test]
fn a_delegated_child_s_refusal_is_read_from_its_runtime_words() {
    let failed = Err(AgentError::Failed {
        subtype: "the child session failed (provider.invalid-request; status 400): No route fits your profile's price cap".into(),
    });
    assert!(refused(&judged(&host(OpenCode), &failed, &[])).contains("price cap"));
    let internal = Err(AgentError::Failed {
        subtype: "the child session failed (provider.internal): upstream exploded".into(),
    });
    assert!(matches!(
        judged(&host(OpenCode), &internal, &[]),
        Judged::Noted(_)
    ));
}

#[test]
fn a_rate_refusal_is_the_pace_s_and_never_fails_the_preflight() {
    let rate = quit(
        "ERROR: exceeded retry limit, last status: 429 Too Many Requests",
        &[],
    );
    let Judged::Said(why) = judged(&host(Codex), &rate, &[]) else {
        panic!("not said")
    };
    assert!(why.contains("request rate"), "{why}");
    let event = r#"{"type":"error","error":{"message":"slow down","status":429}}"#;
    assert!(matches!(
        opencode_judged(&host(OpenCode), event),
        Judged::Said(_)
    ));
}

#[test]
fn an_error_that_may_pass_or_no_reply_leaves_the_model_unchecked() {
    let server = r#"{"type":"error","error":{"type":"provider.internal","message":"upstream exploded","status":500}}"#;
    assert!(matches!(
        opencode_judged(&host(OpenCode), server),
        Judged::Noted(_)
    ));
    let demand = quit(
        "ERROR: We\u{2019}re currently experiencing high demand, which may cause temporary errors.",
        &[],
    );
    assert!(matches!(
        judged(&host(Codex), &demand, &[]),
        Judged::Noted(_)
    ));
    let pi = quit("", &[r#"500: {"message":"upstream exploded"}"#.to_owned()]);
    assert!(matches!(judged(&host(Pi), &pi, &[]), Judged::Noted(_)));
    let late = Err(AgentError::TimedOut(Duration::from_secs(120)));
    let Judged::Noted(why) = judged(&host(Pi), &late, &[]) else {
        panic!("not noted")
    };
    assert!(why.contains("timed out"), "{why}");
}
