use std::path::PathBuf;
use std::time::Duration;

use craft_agent::opencode::stream;
use craft_agent::{AgentReply, Spent};

use super::*;
use crate::run::HostKind::{self, Codex, OpenCode, Pi};
use crate::run::provider::balance_of;
use crate::run::rate::refusal_of;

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
        opencode_server: None,
        identity: crate::run::identity::Identity::default(),
        derived_models: Vec::new(),
    }
}

pub(super) fn quit(stderr: &str, errors: &[String]) -> Result<AgentReply, AgentError> {
    quit_marked(stderr, errors, &[])
}

fn quit_marked(
    stderr: &str,
    errors: &[String],
    marks: &[stream::Marks],
) -> Result<AgentReply, AgentError> {
    Err(AgentError::Quit {
        code: Some(1),
        stderr: stderr.into(),
        stdout: errors.join("\n"),
        errors: errors.to_vec(),
        marks: marks.to_vec(),
        spent: Box::default(),
    })
}

/// opencode's failed run on the one event `printed`, as its backend reads it, with its marks.
pub(super) fn opencode_said(printed: &str) -> (Result<AgentReply, AgentError>, Vec<stream::Marks>) {
    let read = stream::read(printed);
    (quit_marked("", &read.errors, &read.marks), read.marks)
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
    assert!(matches!(
        judged(&host(HostKind::Agy), &quit(message, &[]), &[]),
        Judged::Noted(_)
    ));
    assert!(matches!(judged(&host(Pi), &answer, &[]), Judged::Noted(_)));
}

#[test]
fn agy_model_refusals_leave_the_task_unanswered_with_the_original_reason() {
    use crate::run::outcome::{Outcome, outcome_of, stops};
    use crate::run::task::Task;

    let h = host(HostKind::Agy);
    let task = Task {
        id: "t".into(),
        label: "t".into(),
        model: "opus".into(),
        prompt_file: PathBuf::new(),
        schema_file: PathBuf::new(),
        answer_file: PathBuf::new(),
        agent_type: None,
        consumer_agent: None,
        kind: None,
        needs_skills: None,
    };
    for line in [
        "403 Forbidden for model <denied-billing_error>",
        "403: model <billing_error> is unavailable",
        "403 Access denied for model <vendor/budgetlimiterror>",
        "403: Model <vendor/rate_limit_error> is unavailable",
        "403 Forbidden for model <vendor:billing_error>",
        "403: model <vendor:billing_error> is unavailable",
        "403: model <vendor:rate_limit> is unavailable",
        "403 Access denied for model <vendor:org/budgetlimiterror>",
    ] {
        for reply in [quit(line, &[]), quit("", &[line.into()])] {
            assert_eq!(judged(&h, &reply, &[]), Judged::Refused(line.into()));
            assert!(!stops(&h, reply.as_ref().unwrap_err()));
            let result = outcome_of(&task, reply, &h);
            assert!(
                matches!(&result, Outcome::Unanswered { wrote: Some(w), .. } if w == line),
                "{result:?}"
            );
        }
    }
    for model in ["vendor:rate_limit", "vendor:billing_error"] {
        let selection = format!(
            r#"invalid model selection (--model "{model}" --effort ""): model {model} is not recognized as a known model or custom model in settings"#
        );
        let reply = quit("", std::slice::from_ref(&selection));
        assert_eq!(judged(&h, &reply, &[]), Judged::Refused(selection.clone()));
        assert!(refusal_of(&h, &reply).is_none(), "{selection}");
        assert!(!stops(&h, reply.as_ref().unwrap_err()), "{selection}");
        let result = outcome_of(&task, reply, &h);
        assert!(
            matches!(&result, Outcome::Unanswered { wrote: Some(w), .. } if w == &selection),
            "{result:?}"
        );
    }
}

#[test]
fn agy_keeps_balance_evidence_outside_the_model_identifier() {
    let h = host(HostKind::Agy);
    let model = "403 Forbidden for model <denied-billing_error>";
    let balance = "Request rejected: insufficient_quota";
    let stop = |line: &str| Judged::Limit(format!("{}{line}", crate::run::provider::BALANCE));
    for reply in [
        quit(model, &[balance.into()]),
        quit(balance, &[model.into()]),
        quit("", &[format!("{model}\n{balance}")]),
        quit("", &[format!("{balance}\r{model}")]),
        quit(&format!("{model}\r\n{balance}"), &[]),
        quit(&format!("{balance}\n{model}"), &[]),
    ] {
        assert_eq!(judged(&h, &reply, &[]), stop(balance));
    }
    for line in [
        "403 Forbidden for model <x>: <billing_error>",
        "403: model <rate_limit_error> is unavailable: insufficient_quota",
        "403: billing_error for model <vendor/x>",
        r#"invalid model selection (--model "x" --effort ""): model x is not recognized: billing_error"#,
        "403: <billing_error>",
        "403: submodel <billing_error>",
        "403: error-model <billing_error>",
        "403: model <vendor//billing_error>",
        "403: model <vendor::billing_error>",
        "403: model <vendor:rate_limit>: insufficient_quota",
        "403: model <not billing_error>",
    ] {
        assert_eq!(judged(&h, &quit("", &[line.into()]), &[]), stop(line));
    }
}

#[test]
fn pi_and_agy_read_http_prefixed_statuses() {
    use crate::run::outcome::{Outcome, outcome_of};
    use crate::run::task::Task;

    let task = Task {
        id: "t".into(),
        label: "t".into(),
        model: "opus".into(),
        prompt_file: PathBuf::new(),
        schema_file: PathBuf::new(),
        answer_file: PathBuf::new(),
        agent_type: None,
        consumer_agent: None,
        kind: None,
        needs_skills: None,
    };
    for kind in [HostKind::Agy, Pi] {
        let h = host(kind);
        for line in [
            "HTTP 402 Payment Required",
            "HTTP/1.1 402 Payment Required",
            "HTTP/2 402 Payment Required",
            "http/1.0 402",
        ] {
            let answer = quit("", &[line.into()]);
            let expected = format!("{}{line}", crate::run::provider::BALANCE);
            assert_eq!(judged(&h, &answer, &[]), Judged::Limit(expected.clone()));
            assert!(refusal_of(&h, &answer).is_none(), "{kind:?}: {line}");
            assert_eq!(outcome_of(&task, answer, &h), Outcome::Limit(expected));
        }
        for line in [
            "HTTP 403 Forbidden",
            "HTTP/2 403 Forbidden",
            "HTTP 405 Method Not Allowed",
            "HTTP/1.1 403 Forbidden for model <google:gemini-2.5-pro>",
        ] {
            for answer in [quit("", &[line.into()]), quit(line, &[])] {
                assert_eq!(
                    judged(&h, &answer, &[]),
                    Judged::Refused(line.into()),
                    "{kind:?}: {line}"
                );
            }
        }
        for line in [
            "HTTP/1.1 429",
            "HTTP/2 429",
            "HTTP/1.1 429: slow down",
            "HTTP/2 429 Too Many Requests",
        ] {
            for answer in [quit("", &[line.into()]), quit(line, &[])] {
                assert!(
                    matches!(judged(&h, &answer, &[]), Judged::Said(_)),
                    "{kind:?}: {line}"
                );
                assert_eq!(
                    refusal_of(&h, &answer).map(|r| r.said),
                    Some(line.to_owned()),
                    "{kind:?}: {line}"
                );
            }
        }
    }
}

#[test]
fn pi_and_agy_reject_http_prefixed_prose_and_counts() {
    for kind in [HostKind::Agy, Pi] {
        let h = host(kind);
        for prose in [
            "403 lines checked",
            "HTTP/2 requests: 429",
            "HTTP 403 lines checked",
            "HTTP/2 403 forbidden requests",
            "HTTP/2 402 requests",
            "HTTP/2 429 requests",
            "HTTP/foo 403 Forbidden",
            "HTTP/ 403 Forbidden",
            "HTTP/1..1 403 Forbidden",
            "HTTP/1. 403 Forbidden",
            "HTTP/1.1 4020 Payment Required",
        ] {
            for answer in [quit("", &[prose.into()]), quit(prose, &[])] {
                assert!(
                    matches!(judged(&h, &answer, &[]), Judged::Noted(_)),
                    "{kind:?}: {prose}"
                );
                assert!(balance_of(&h, answer.as_ref().unwrap_err()).is_none());
                assert!(refusal_of(&h, &answer).is_none());
            }
        }
    }
}

#[test]
fn agy_uses_the_real_rate_or_cap_beside_a_model_name_and_only_agy_excludes_it() {
    let h = host(HostKind::Agy);
    let line = "403: model <billing_error> is unavailable";
    let cap = format!("{line}: budgetlimiterror");
    assert_eq!(judged(&h, &quit(&cap, &[]), &[]), Judged::Limit(cap));
    let rate = "rate limit for model <retry-after-42>: retry-after: 7";
    let refusal = refusal_of(&h, &quit(rate, &[])).unwrap();
    assert_eq!(refusal.said, rate);
    assert_eq!(refusal.hint, Some(Duration::from_secs(7)));
    assert!(matches!(
        judged(&host(OpenCode), &quit("", &[line.into()]), &[]),
        Judged::Limit(_)
    ));
}

#[test]
fn agy_does_not_classify_stdout_as_another_host_diagnostic() {
    use crate::run::outcome::{Outcome, outcome_of, stops};
    use crate::run::task::Task;

    let h = host(HostKind::Agy);
    let task = Task {
        id: "t".into(),
        label: "t".into(),
        model: "opus".into(),
        prompt_file: PathBuf::new(),
        schema_file: PathBuf::new(),
        answer_file: PathBuf::new(),
        agent_type: None,
        consumer_agent: None,
        kind: None,
        needs_skills: None,
    };
    for stdout in [
        "Weekly limit reached",
        "Authentication required",
        "402",
        "403 Forbidden",
    ] {
        let reply = Err(AgentError::Quit {
            code: Some(1),
            stderr: "429: slow down".into(),
            stdout: stdout.into(),
            errors: Vec::new(),
            marks: Vec::new(),
            spent: Box::default(),
        });
        assert!(
            matches!(judged(&h, &reply, &[]), Judged::Said(_)),
            "{reply:?}"
        );
        assert!(!stops(&h, reply.as_ref().unwrap_err()));
        assert!(matches!(
            outcome_of(&task, reply, &h),
            Outcome::Unanswered { .. }
        ));
    }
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
            "402 requests in the last minute\n429: slow down",
            "403 requests processed\n429: slow down",
            "upstream failure\n429: slow down",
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
        "403 errors in the last minute",
        "404 items processed",
        "403 files skipped",
        "404 lines deleted",
        "403 forbidden widgets",
        "403 forbidden files",
        "404 not found pages",
        "403 unauthorized users",
        "403 failed checks",
        "400 bad request payloads",
        "403 forbidden-widgets",
        "403 forbidden and skipped files",
        "403 access denied events",
        "402 Payment Required errors",
        "402 Payment Required requests",
        "404 model not found errors",
        "400 invalid request items",
        "400 invalid requests",
        "403 forbidden HTTP/2 requests",
        "402 requests",
        "403 requests processed",
        "429 tokens",
        "402.3 ms",
        "402 unauthorized requests",
        "402 failed requests",
        "403 failed requests",
        "403 unauthorized requests",
        "403 unauthorized requests for 30 seconds",
        "403 unauthorized requests for 100 tokens",
        "403 forbidden requests because the model requires more tokens",
        "403 denied API requests",
        "403 forbidden requests after 10 attempts",
        "403 unauthorized v2 API requests",
        "403 HTTP 2 requests",
        "403 requests to 2 endpoints in 5 seconds",
        "404 failed requests",
        "403 rejected API calls",
        "404 cached responses",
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
            "402 Payment Required credits exhausted",
            "402 Payment Required account suspended",
            "loading plugins\n402: payment required",
            "429: slow down\n402 Payment Required",
            "402 Payment Required\n429: slow down",
        ] {
            for answer in [
                quit(stderr, &message),
                quit(stderr, &[]),
                quit("", &[format!("upstream failure\n{stderr}")]),
            ] {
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
fn pi_and_agy_report_the_refusing_line_even_beside_an_unrelated_error() {
    let message = ["upstream failure".into()];
    for kind in [HostKind::Agy, Pi] {
        let h = host(kind);
        for line in ["408: timeout", "409: conflict", "425", "499: closed"] {
            assert!(matches!(
                judged(&h, &quit(line, &message), &[]),
                Judged::Noted(_)
            ));
        }
        for line in [
            "403 You cannot make requests",
            "403 access denied",
            "404 model not found",
            "404 The model `gpt-4` does not exist or you do not have access to it.",
            "403 The model `x` is disabled and cannot be used",
            "401 Invalid API key provided",
            "400 Invalid model name",
            "400 Invalid request body",
            "400 Unknown model specified",
            "404 unknown model gpt-99",
            "400 invalid model foo",
            "403 Forbidden",
            "403 Forbidden after 3 attempts",
            "403 Forbidden: invalid API key",
            "403 Forbidden - account disabled",
            "403: Forbidden",
            "403 Access Denied",
            "400 Bad Request",
            "403 Forbidden for this request",
            "403 Forbidden on all requests",
            "403 Access denied while processing requests",
            "403 Forbidden when processing requests",
            "403 Access denied because requests to this model require additional tokens",
            "403 Permission denied since the account has insufficient tokens",
            "403 Forbidden as requests are disabled",
            "403 Forbidden after 3 attempts to send requests",
            "403 Access denied after 5 seconds while processing requests",
            "403 Access denied after 10 requests",
            "403 Forbidden beyond 7 API calls",
            "405 Method Not Allowed",
            "413 Payload Too Large",
        ] {
            for answer in [
                quit("", &[line.into()]),
                quit(line, &message),
                quit(line, &[]),
                quit("", &[format!("upstream failure\n{line}")]),
            ] {
                assert_eq!(judged(&h, &answer, &[]), Judged::Refused(line.into()));
            }
        }
    }
}

#[test]
fn pi_no_answer_uses_only_statuses_from_stderr_for_task_stops_and_pacing() {
    let h = host(Pi);
    for (stderr, balance, pace) in [
        ("upstream failure\n402", true, false),
        ("upstream failure\n429: slow down", false, true),
        ("429: slow down\n402 Payment Required", true, false),
        ("402 failed requests", false, false),
        (
            "<html>Insufficient Balance</html>\n429: slow down",
            false,
            true,
        ),
        ("<html>Too Many Requests</html>\n402", true, false),
    ] {
        let error = AgentError::NoAnswer {
            stderr: stderr.into(),
            stdout: "402 Payment Required\n429: slow down".into(),
            spent: Spent::default(),
        };
        assert_eq!(balance_of(&h, &error).is_some(), balance);
        assert_eq!(refusal_of(&h, &Err(error)).is_some(), pace);
    }
}

#[test]
fn pi_keeps_its_plain_model_refusals_and_explicit_balance_lines() {
    let h = host(Pi);
    let probe = |message: &str| judged(&h, &quit("", &[message.to_owned()]), &[]);
    assert!(matches!(probe("404 model not found"), Judged::Refused(_)));
    assert!(matches!(probe("403 access denied"), Judged::Refused(_)));
    assert!(matches!(
        probe("403 You cannot make requests"),
        Judged::Refused(_)
    ));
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
fn pi_checks_the_channel_with_the_status_for_a_page() {
    let h = host(Pi);
    for page in [
        "503 <html>\n402 Payment Required\n</html>",
        "403 <html>\n402: Insufficient Balance\n</html>",
        "403 <html>\n429 Too Many Requests\n</html>",
        "403 <!doctype html>\n<title>Forbidden</title>\nInsufficient Balance\n<p>Denied</p>",
        "<html>Gateway</html>\n403 jobs pending",
    ] {
        for answer in [quit(page, &[]), quit("", &[page.into()])] {
            assert!(
                matches!(judged(&h, &answer, &[]), Judged::Noted(_)),
                "{answer:?}"
            );
            assert!(balance_of(&h, answer.as_ref().unwrap_err()).is_none());
            assert!(refusal_of(&h, &answer).is_none());
        }
    }
    let answer = quit("403 access denied", &["503 <html>Gateway</html>".into()]);
    assert_eq!(
        judged(&h, &answer, &[]),
        Judged::Refused("403 access denied".into())
    );
}

#[test]
fn pi_keeps_independent_diagnostics_on_either_side_of_a_page() {
    let h = host(Pi);
    let page =
        "503 <html>\n402: Insufficient Balance (proxy)\n429 Too Many Requests (proxy)\n</html>";
    for (line, balance, pace) in [
        ("402", true, false),
        ("402: payment required", true, false),
        ("Insufficient Balance", true, false),
        ("429: slow down", false, true),
        ("429 Too Many Requests", false, true),
        ("rate limit exceeded", false, true),
        ("403: <gateway/>", false, false),
    ] {
        for text in [format!("{page}\n{line}"), format!("{line}\n{page}")] {
            for answer in [quit(&text, &[]), quit("", std::slice::from_ref(&text))] {
                let probe = judged(&h, &answer, &[]);
                let stop = balance_of(&h, answer.as_ref().unwrap_err());
                let rate = refusal_of(&h, &answer);
                assert_eq!(stop.is_some(), balance, "{answer:?}");
                assert_eq!(
                    rate.as_ref().map(|r| r.said.as_str()),
                    pace.then_some(line),
                    "{answer:?}"
                );
                if balance {
                    assert!(
                        matches!(probe, Judged::Limit(ref why) if why.ends_with(line)),
                        "{probe:?}"
                    );
                } else if pace {
                    assert!(
                        matches!(probe, Judged::Said(ref why) if why.contains(line)),
                        "{probe:?}"
                    );
                } else {
                    assert_eq!(probe, Judged::Refused(line.into()));
                }
            }
        }
    }
}

#[test]
fn model_names_in_angle_brackets_and_pi_refusals_still_count() {
    let h = host(HostKind::Agy);
    let probe = |error: &str| judged(&h, &quit("", &[error.to_owned()]), &[]);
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

#[test]
fn a_402_proxy_page_leaves_the_model_unchecked() {
    let oc = host(OpenCode);
    let event_402_page = r#"{"type":"error","error":{"type":"provider.quota","message":"Provider request failed with HTTP 402 (POST https://api.example/v1/messages)","status":402,"response":{"body":"<!DOCTYPE html><html><head><title>Proxy</title></head><body>402</body></html>"}}}"#;
    assert!(matches!(
        opencode_judged(&oc, event_402_page),
        Judged::Noted(_)
    ));

    let page_mark = [Marks {
        status: Some(402),
        kind: "provider.quota".into(),
        page: true,
    }];
    let without_html = quit(
        "",
        &["Provider request failed with HTTP 402 (status 402; provider.quota)".into()],
    );
    let without_html_marked = quit_marked(
        "",
        &["Provider request failed with HTTP 402 (status 402; provider.quota)".into()],
        &page_mark,
    );
    let with_html = quit(
        "",
        &["<html><body>402 Insufficient Balance</body></html> (status 402)".into()],
    );
    for (outcome, marks) in [
        (&without_html, &page_mark[..]),
        (&without_html_marked, &[][..]),
        (&with_html, &page_mark[..]),
        (&with_html, &[][..]),
    ] {
        assert!(matches!(judged(&oc, outcome, marks), Judged::Noted(_)));
    }
}

#[test]
fn preflight_page_bypass_runs_before_limit_cap_and_login_checks() {
    let oc = host(OpenCode);
    for event in [
        r#"{"type":"error","error":{"type":"provider.budget-limit","message":"You've hit your usage limit. Not logged in.","status":402,"response":{"body":"<!DOCTYPE html><html><body>Proxy</body></html>"}}}"#,
        r#"{"type":"error","error":{"type":"provider.quota","message":"Insufficient Balance","status":402,"response":{"body":"<!DOCTYPE html><html><body>Proxy</body></html>"}}}"#,
        r#"{"type":"error","error":{"type":"provider.budget-limit","message":"","response":{"body":"<!DOCTYPE html><html><body>Proxy</body></html>"}}}"#,
    ] {
        let (outcome, marks) = opencode_said(event);
        assert!(
            matches!(judged(&oc, &outcome, &marks), Judged::Noted(_)),
            "{event}"
        );
        assert!(
            matches!(judged(&oc, &outcome, &[]), Judged::Noted(_)),
            "{event} (fallback to Quit.marks)"
        );
    }

    for subtype in [
        "the child session failed (provider.quota; status 402; page): Provider request failed with HTTP 402 (POST https://api.example/v1/messages)",
        "the child session failed (provider.quota; status 402): <html><body>402 Proxy</body></html>",
        "the child session failed (provider.budget-limit; status 402; page): You've hit your usage limit. Not logged in.",
    ] {
        let child = Err(AgentError::Failed {
            subtype: subtype.into(),
        });
        assert!(
            matches!(judged(&oc, &child, &[]), Judged::Noted(_)),
            "{subtype}"
        );
    }

    for stderr in [
        "ERROR: unexpected status 402 Payment Required: <html><title>Proxy</title></html>, url: https://x",
        "ERROR: unexpected status 402 Payment Required:\n<!DOCTYPE html><html><head><title>Proxy</title></head><body>402</body></html>",
        "ERROR: unexpected status 402 Payment Required: You've hit your usage limit\n<!DOCTYPE html><html><body>Not logged in</body></html>",
    ] {
        let codex_page = quit(stderr, &[]);
        assert!(
            matches!(judged(&host(Codex), &codex_page, &[]), Judged::Noted(_)),
            "{stderr}"
        );
    }
    // A real Codex 404 after an earlier multi-line HTML proxy page still refuses.
    let codex_after_page = quit(
        "ERROR: unexpected status 402 Payment Required:\n<!DOCTYPE html><html><body>Proxy</body></html>\nERROR: unexpected status 404 Not Found: The model `x` does not exist, url: https://x",
        &[],
    );
    assert!(matches!(
        judged(&host(Codex), &codex_after_page, &[]),
        Judged::Refused(_)
    ));
}

#[test]
fn a_non_page_402_still_stops_preflight_as_a_balance_limit() {
    let oc = host(OpenCode);
    let real_event = r#"{"type":"error","error":{"type":"provider.quota","message":"Insufficient Balance","status":402,"response":{"body":"{\"error\":{\"message\":\"Insufficient Balance\",\"type\":\"insufficient_balance_error\"}}"}}}"#;
    let direct_mark = [Marks {
        status: Some(402),
        kind: "provider.quota".into(),
        page: false,
    }];
    let direct_quit = quit_marked(
        "",
        &["Provider request failed with HTTP 402 (status 402; provider.quota)".into()],
        &direct_mark,
    );
    let real_child = Err(AgentError::Failed {
        subtype: "the child session failed (provider.quota; status 402): Payment needed".into(),
    });
    for outcome in [
        opencode_judged(&oc, real_event),
        judged(&oc, &direct_quit, &direct_mark),
        judged(&oc, &direct_quit, &[]),
        judged(&oc, &real_child, &[]),
    ] {
        assert!(
            matches!(outcome, Judged::Limit(ref text) if text.starts_with(crate::run::provider::BALANCE)),
            "{outcome:?}"
        );
    }
}

#[test]
fn a_402_prefix_or_quoted_status_in_a_429_message_never_overrides_rate_pacing() {
    let oc = host(OpenCode);
    for printed in [
        r#"{"type":"error","error":{"type":"provider.quota","message":"402: requests processed before throttling","status":429}}"#,
        r#"{"type":"error","error":{"type":"provider.rate-limit","message":"throttled\n402: requests processed before throttling","status":429}}"#,
        r#"{"type":"error","error":{"type":"provider.rate-limit","message":"upstream reported status: 402 before throttling","status":429}}"#,
        r#"{"type":"error","error":{"type":"provider.rate-limit","message":"Upstream error (status 402)","status":429}}"#,
        r#"{"type":"error","error":{"type":"provider.rate-limit","message":"Rate limit reached (status 402)"}}"#,
    ] {
        let (outcome, marks) = opencode_said(printed);
        assert!(
            matches!(judged(&oc, &outcome, &marks), Judged::Said(_)),
            "{printed}"
        );
        assert!(
            balance_of(&oc, outcome.as_ref().unwrap_err()).is_none(),
            "{printed}"
        );
        assert!(refusal_of(&oc, &outcome).is_some(), "{printed}");
    }
    for subtype in [
        "the child session failed (provider.quota; status 429): 402: requests processed before throttling",
        "the child session failed (unknown; status 429): 402: requests processed before throttling",
        "the child session failed (provider.rate-limit; status 429): throttled\n402: requests processed before throttling",
        "the child session failed (provider.rate-limit; status 429): upstream reported status: 402 before throttling",
    ] {
        let child = Err(AgentError::Failed {
            subtype: subtype.into(),
        });
        assert!(
            matches!(judged(&oc, &child, &[]), Judged::Said(_)),
            "{subtype}"
        );
        assert!(
            balance_of(&oc, child.as_ref().unwrap_err()).is_none(),
            "{subtype}"
        );
        assert!(refusal_of(&oc, &child).is_some(), "{subtype}");
    }
    let codex_429 = quit(
        "ERROR: exceeded retry limit, last status: 429 Too Many Requests: upstream status: 402",
        &[],
    );
    assert!(matches!(
        judged(&host(Codex), &codex_429, &[]),
        Judged::Said(_)
    ));
    assert!(balance_of(&host(Codex), codex_429.as_ref().unwrap_err()).is_none());
    assert!(refusal_of(&host(Codex), &codex_429).is_some());
}

#[test]
fn untrusted_status_402_in_opencode_message_without_numeric_status_never_stops_preflight() {
    let oc = host(OpenCode);
    for printed in [
        r#"{"type":"error","error":{"message":"Upstream error (status 402)"}}"#,
        r#"{"type":"error","error":{"message":"Upstream error (status 402)","status":"429"}}"#,
        r#"{"type":"error","error":{"type":"provider.rate-limit","message":"Upstream error (status 402)"}}"#,
    ] {
        let (outcome, marks) = opencode_said(printed);
        assert!(
            matches!(judged(&oc, &outcome, &marks), Judged::Noted(_)),
            "{printed}"
        );
        assert!(
            matches!(judged(&oc, &outcome, &[]), Judged::Noted(_)),
            "{printed} (fallback to Quit.marks)"
        );
        assert!(
            balance_of(&oc, outcome.as_ref().unwrap_err()).is_none(),
            "{printed}"
        );
    }
}

#[test]
fn earlier_proxy_pages_followed_by_non_page_errors_never_trigger_limit_or_login() {
    // Earlier Codex multi-line HTML captive portal followed by a later non-page 503 or 404.
    let codex = host(Codex);
    let portal = "ERROR: unexpected status 402 Payment Required: You've hit your usage limit\n<!DOCTYPE html>\n<html><body>Not logged in</body></html>";
    let codex_503 = quit(
        &format!(
            "{portal}\nERROR: unexpected status 503 Service Unavailable: upstream busy, url: https://x"
        ),
        &[],
    );
    assert!(matches!(judged(&codex, &codex_503, &[]), Judged::Noted(_)));

    let codex_404 = quit(
        &format!(
            "{portal}\nERROR: unexpected status 404 Not Found: The model `x` does not exist, url: https://x"
        ),
        &[],
    );
    let codex_404_judged = judged(&codex, &codex_404, &[]);
    let why = refused(&codex_404_judged);
    assert!(why.contains("404 Not Found"), "{why}");
    assert!(!why.starts_with("Codex is not logged in"), "{why}");

    // Earlier OpenCode page-marked error event followed by a later non-page 503 or 404.
    let oc = host(OpenCode);
    let oc_page = r#"{"type":"error","error":{"type":"provider.budget-limit","message":"You've hit your usage limit. Not logged in.","status":402,"response":{"body":"<!DOCTYPE html><html><body>Proxy</body></html>"}}}"#;
    let oc_503 = r#"{"type":"error","error":{"type":"provider.internal","message":"Service unavailable","status":503}}"#;
    let oc_404 = r#"{"type":"error","error":{"type":"provider.invalid-request","message":"model not found","status":404}}"#;
    let (both_503, marks_503) = opencode_said(&format!("{oc_page}\n{oc_503}"));
    assert!(matches!(
        judged(&oc, &both_503, &marks_503),
        Judged::Noted(_)
    ));
    assert!(matches!(judged(&oc, &both_503, &[]), Judged::Noted(_)));

    let (both_404, marks_404) = opencode_said(&format!("{oc_page}\n{oc_404}"));
    let oc_404_judged = judged(&oc, &both_404, &marks_404);
    let why = refused(&oc_404_judged);
    assert!(why.contains("model not found"), "{why}");
    assert_eq!(refused(&judged(&oc, &both_404, &[])), why);

    // Marks supplied only via the `marks` argument still exclude the earlier page entry.
    let unmarked_quit = quit(
        "",
        &[
            "You've hit your usage limit (status 402; provider.budget-limit)".into(),
            "Service unavailable (status 503)".into(),
        ],
    );
    assert!(matches!(
        judged(&oc, &unmarked_quit, &marks_503),
        Judged::Noted(_)
    ));
}

#[test]
fn pi_html_proxy_page_with_limit_or_login_words_leaves_model_unchecked() {
    let pi = host(Pi);
    for page in [
        "503 <html><body>You've hit your usage limit. Not logged in.</body></html>",
        "<!doctype html><html><head><title>Portal</title></head><body>You've hit your usage limit\nNo API key found for openai.</body></html>",
        "403 <html><body>\nError: Model \"x\" not found.\nNo API key found\n</body></html>",
    ] {
        for answer in [quit(page, &[]), quit("", &[page.into()])] {
            assert!(
                matches!(judged(&pi, &answer, &[]), Judged::Noted(_)),
                "{answer:?}"
            );
            assert!(balance_of(&pi, answer.as_ref().unwrap_err()).is_none());
            assert!(refusal_of(&pi, &answer).is_none());
        }
    }

    let oc = host(OpenCode);
    for words in [
        "Error: Model \"x\" not found.",
        "You've hit your usage limit",
    ] {
        let page = format!("<!doctype html>\n<html><body>\n{words}\n</body></html>");
        let got = judged(&oc, &quit(&page, &[]), &[]);
        assert!(matches!(got, Judged::Noted(_)), "{words}: {got:?}");
    }
}

#[test]
fn a_minified_page_s_usage_words_stop_neither_pi_nor_codex() {
    let page = "<!doctypehtml><title>M</title><p>You've hit your usage limit</p>";
    let from_pi = format!("503 {page}");
    let status = "ERROR: unexpected status 503 Service Unavailable:";
    for (kind, answer) in [
        (Pi, quit("", std::slice::from_ref(&from_pi))),
        (Pi, quit(&from_pi, &[])),
        (Codex, quit(&format!("{status} {page}"), &[])),
        (Codex, quit(&format!("{status}\n{page}"), &[])),
    ] {
        let host = host(kind);
        let got = judged(&host, &answer, &[]);
        assert!(matches!(got, Judged::Noted(_)), "{answer:?}: {got:?}");
        assert!(
            !crate::run::outcome::stops(&host, answer.as_ref().unwrap_err()),
            "{answer:?}"
        );
    }
}

#[test]
fn genuine_stop_followed_by_trailing_proxy_page_is_not_swallowed() {
    let oc = host(OpenCode);
    let oc_402 = r#"{"type":"error","error":{"type":"provider.quota","message":"Insufficient Balance","status":402,"response":{"body":"{\"error\":{\"message\":\"Insufficient Balance\",\"type\":\"insufficient_balance_error\"}}"}}}"#;
    let oc_limit = r#"{"type":"error","error":{"type":"provider.rate-limit","message":"You've hit your usage limit. Try again in 3 hours.","status":429}}"#;
    let oc_page = r#"{"type":"error","error":{"type":"provider.auth","message":"Provider request failed with HTTP 403","status":403,"response":{"body":"<!DOCTYPE html><html><body>Cloudflare</body></html>"}}}"#;

    let (both_402, marks_402) = opencode_said(&format!("{oc_402}\n{oc_page}"));
    for m in [&marks_402[..], &[][..]] {
        assert!(
            matches!(judged(&oc, &both_402, m), Judged::Limit(ref t) if t.starts_with(crate::run::provider::BALANCE)),
            "oc 402 + trailing page: {:?}",
            judged(&oc, &both_402, m)
        );
    }

    let (both_limit, marks_limit) = opencode_said(&format!("{oc_limit}\n{oc_page}"));
    for m in [&marks_limit[..], &[][..]] {
        assert!(
            matches!(judged(&oc, &both_limit, m), Judged::Limit(_)),
            "oc usage limit + trailing page: {:?}",
            judged(&oc, &both_limit, m)
        );
    }

    let codex = host(Codex);
    let codex_402_then_page = quit(
        "ERROR: unexpected status 402 Payment Required: Insufficient Balance, url: https://x\nERROR: unexpected status 502 Bad Gateway: <html><body>Proxy</body></html>, url: https://x",
        &[],
    );
    assert!(
        matches!(judged(&codex, &codex_402_then_page, &[]), Judged::Limit(ref t) if t.starts_with(crate::run::provider::BALANCE))
    );

    let codex_page_stderr_login_stdout = Err(AgentError::Quit {
        code: Some(1),
        stderr: "ERROR: unexpected status 502 Bad Gateway: <html><body>Proxy</body></html>".into(),
        stdout: "Not logged in".into(),
        errors: Vec::new(),
        marks: Vec::new(),
        spent: Box::default(),
    });
    let judged_login = judged(&codex, &codex_page_stderr_login_stdout, &[]);
    assert!(refused(&judged_login).contains("not logged in"));
}

#[test]
fn codex_diagnostics_after_closed_html_page_are_preserved_and_non_page_402_is_not_tainted() {
    let codex = host(Codex);
    for stderr in [
        "ERROR: unexpected status 502 Bad Gateway: <html><body>Proxy</body></html>\nNot logged in",
        "ERROR: unexpected status 402 Payment Required:\n<!DOCTYPE html><html><body>Proxy</body></html>\nNot logged in",
        "ERROR: unexpected status 402 Payment Required: <!--\n  Proxy\n-->\n<!DOCTYPE html><html><body>Proxy</body></html>\nNot logged in",
    ] {
        let out = quit(stderr, &[]);
        let res = judged(&codex, &out, &[]);
        assert!(
            refused(&res).contains("not logged in"),
            "{stderr} -> {res:?}"
        );
    }

    let model_after_page = quit(
        "ERROR: unexpected status 402 Payment Required:\n<!-- proxy -->\n<!DOCTYPE html>\n<html>\n<body>You've hit your usage limit</body>\n</html>\nERROR: The 'o9' model is not supported when using Codex with a ChatGPT account.",
        &[],
    );
    let model_res = judged(&codex, &model_after_page, &[]);
    assert!(
        refused(&model_res).contains("The 'o9' model is not supported"),
        "{model_res:?}"
    );

    // An unrelated later HTML page after a non-HTML diagnostic must never retroactively taint an
    // earlier genuine 402 line.
    let login_then_html = "ERROR: unexpected status 402 Payment Required: Insufficient Balance\nNot logged in\n<html>later page</html>";
    assert_eq!(
        codex_own_lines(login_then_html),
        vec![(
            "ERROR: unexpected status 402 Payment Required: Insufficient Balance".to_owned(),
            false
        )]
    );
    let login_res = judged(&codex, &quit(login_then_html, &[]), &[]);
    assert!(
        refused(&login_res).contains("not logged in"),
        "{login_res:?}"
    );

    let info_then_html = "ERROR: unexpected status 402 Payment Required: Insufficient Balance\nINFO: retrying\n<html>later page</html>";
    let info_quit = quit(info_then_html, &[]);
    assert!(balance_of(&codex, info_quit.as_ref().unwrap_err()).is_some());
    assert!(
        matches!(judged(&codex, &info_quit, &[]), Judged::Limit(ref t) if t.starts_with(crate::run::provider::BALANCE))
    );
}

#[test]
fn pi_and_agy_reject_counted_prose_after_402_colon_beside_rate_limit() {
    let text = "429: slow down\n402: requests processed before throttling";
    for kind in [HostKind::Agy, Pi] {
        let h = host(kind);
        for answer in [quit(text, &[]), quit("", &[text.into()])] {
            assert_eq!(
                balance_of(&h, answer.as_ref().unwrap_err()),
                None,
                "{kind:?}: {answer:?}"
            );
            assert!(refusal_of(&h, &answer).is_some(), "{kind:?}: {answer:?}");
            assert!(
                matches!(judged(&h, &answer, &[]), Judged::Said(_)),
                "{kind:?}: {answer:?}"
            );
        }
    }
}

/// codex-cli 0.179.0 against a stand-in proxy: the page's body starts on the status line, whatever
/// it opens with, and is cut at 1000 bytes, so its document may never close.
#[test]
fn a_codex_page_opening_with_a_comment_or_cut_short_stops_nothing() {
    let codex = host(Codex);
    for stderr in [
        "ERROR: Reconnecting... 1/1\nERROR: unexpected status 402 Payment Required: <!--\n  You've hit your usage limit\n-->\n<!DOCTYPE html>\n<html><body>Not logged in</body></html>, url: http://x/v1/responses",
        "ERROR: unexpected status 402 Payment Required: <!--\n  Not logged in..., url: http://x/v1/responses",
        "ERROR: unexpected status 402 Payment Required: <!DOCTYPE html>\n<html>\n<style>\n.c44 { color: red;..., url: http://x/v1/responses",
    ] {
        let page = quit(&format!("{stderr}\n{stderr}"), &[]);
        assert!(
            matches!(judged(&codex, &page, &[]), Judged::Noted(_)),
            "{stderr}"
        );
        let e = page.as_ref().unwrap_err();
        assert!(!crate::run::outcome::stops(&codex, e), "{stderr}");
        assert!(refusal_of(&codex, &page).is_none(), "{stderr}");
    }
}

/// Codex's stderr carries its commands' output: markup of the reviewed repository, or a page cut
/// short, never closes there and must not hide the stop Codex itself says after it.
#[test]
fn an_unclosed_document_before_codex_s_own_stop_does_not_hide_it() {
    let codex = host(Codex);
    let limit = "ERROR: You\u{2019}ve hit your usage limit. Upgrade to Pro (https://chatgpt.com/explore/pro) or try again later.";
    let model = "ERROR: The 'o9' model is not supported when using Codex with a ChatGPT account.";
    for before in [
        "exec\nhead -2 web/index.html succeeded:\n<!doctype html>\n<html lang=\"en\">",
        "ERROR: unexpected status 502 Bad Gateway: <html>\n<head>..., url: http://x/v1/responses",
    ] {
        let stopped = quit(&format!("{before}\n{limit}\n{limit}"), &[]);
        assert!(
            matches!(judged(&codex, &stopped, &[]), Judged::Limit(_)),
            "{before}"
        );
        assert!(
            crate::run::outcome::stops(&codex, stopped.as_ref().unwrap_err()),
            "{before}"
        );
        let refusing = quit(&format!("{before}\n{model}"), &[]);
        assert!(refused(&judged(&codex, &refusing, &[])).contains("'o9' model"));
    }
}

/// pi 1.10.0's failed message against a stand-in proxy answering 402: the status, a space and the
/// body as it came, so a page that opens with a comment or never closes shows no status of its own.
#[test]
fn a_page_as_pi_prints_it_leaves_the_model_unchecked() {
    let pi = host(Pi);
    for said in [
        "402 <html>\r\n<head><title>402</title></head>\r\n<body>\r\n<h1>402 Payment Required</h1>\r\n</body>\r\n</html>\r\n",
        "402 <!--\n  Proxy notice\n-->\n<!DOCTYPE html>\n<html><body>Blocked</body></html>\n",
        "402 <!DOCTYPE html>\n<html>\n<style>\n.c0 { color: red; }\n402: Payment Required",
    ] {
        let page = quit("", &[said.into()]);
        assert!(
            matches!(judged(&pi, &page, &[]), Judged::Noted(_)),
            "{said}"
        );
        assert!(
            !crate::run::outcome::stops(&pi, page.as_ref().unwrap_err()),
            "{said}"
        );
    }
}

/// A 429 the host states in its own slot paces the run whoever answered it, its wait kept, and a
/// page's words are read for no stop; a page on any other status neither paces nor stops (realm
/// @nick/craft, node #889).
#[test]
fn a_429_the_host_states_paces_the_run_though_its_body_is_a_page() {
    let page = "<html><title>429</title>(status 429) You've hit your usage limit. Insufficient Balance. Not logged in. Try again in 99s</html>";
    let new = |status: u16| {
        format!(
            r#"{{"type":"error","error":{{"type":"provider.quota","message":"Provider request failed with HTTP {status} (status 429)","status":{status},"retryAfterMs":7000,"response":{{"body":"{page}"}}}}}}"#
        )
    };
    let old = |status: u16| {
        format!(
            r#"{{"type":"error","error":{{"name":"APIError","data":{{"message":"{page}","statusCode":{status},"responseHeaders":{{"retry-after":"7"}},"responseBody":"{page}"}}}}}}"#
        )
    };
    let inline = |status: u16| {
        format!(
            r#"{{"type":"error","error":{{"message":"{page}","status":{status},"retryAfterMs":7000}}}}"#
        )
    };
    let child = |status: u16, words: &str| {
        let subtype = format!(
            "the child session failed (provider.quota; status {status}{}): {words}",
            if words == page { "" } else { "; page" }
        );
        (Err(AgentError::Failed { subtype }), Vec::new())
    };
    let codex = |status: u16, body: &str| {
        let line = format!("ERROR: unexpected status {status} Reason: {body}, url: u");
        (quit(&line, &[]), Vec::new())
    };
    let forms = |status: u16| {
        [
            ("event", OpenCode, opencode_said(&new(status)), Some(7)),
            ("1.x event", OpenCode, opencode_said(&old(status)), Some(7)),
            (
                "page in words",
                OpenCode,
                opencode_said(&inline(status)),
                Some(7),
            ),
            (
                "child",
                OpenCode,
                child(status, "Insufficient Balance (status 429)"),
                None,
            ),
            ("child's page", OpenCode, child(status, page), None),
            ("codex", Codex, codex(status, page), None),
            (
                "codex comment",
                Codex,
                codex(status, "<!--\nx\n-->\n<html>Not logged in</html>"),
                None,
            ),
        ]
    };
    for (name, kind, (outcome, marks), wait) in forms(429) {
        let h = host(kind);
        assert!(
            !crate::run::outcome::stops(&h, outcome.as_ref().unwrap_err()),
            "{name}"
        );
        let refusal = refusal_of(&h, &outcome).unwrap_or_else(|| panic!("{name} is not paced"));
        assert_eq!(refusal.hint, wait.map(Duration::from_secs), "{name}");
        assert!(
            refusal.said.contains("status 429"),
            "{name}: {}",
            refusal.said
        );
        assert!(!refusal.said.contains('<'), "{name}: {}", refusal.said);
        let got = judged(&h, &outcome, &marks);
        assert!(matches!(got, Judged::Said(_)), "{name}: {got:?}");
    }
    for status in [402, 403, 503] {
        for (name, kind, (outcome, marks), _) in forms(status) {
            let h = host(kind);
            assert!(
                !crate::run::outcome::stops(&h, outcome.as_ref().unwrap_err()),
                "{status} {name}"
            );
            assert!(refusal_of(&h, &outcome).is_none(), "{status} {name}");
            let got = judged(&h, &outcome, &marks);
            assert!(matches!(got, Judged::Noted(_)), "{status} {name}: {got:?}");
        }
    }
}

/// The refusal said for Codex's paged 429 is its own line up to the body, cut as the others are:
/// no word of the page reaches it or its wait.
#[test]
fn codex_s_paged_429_says_no_word_of_the_page() {
    let codex = host(Codex);
    let long = "r".repeat(400);
    for (reason, body, said) in [
        (
            "Too Many Requests",
            "blocked, try again in 99s <html>x</html>",
            "Too Many Requests",
        ),
        (
            "Too Many Requests",
            "\n<html>Retry: <b>try again in 99s</b></html>",
            "Too Many Requests",
        ),
        (
            "<unknown status code>",
            "<!-- try again in 99s -->",
            "<unknown status code>",
        ),
        (long.as_str(), "<html>x</html>", "r"),
    ] {
        let line = format!("ERROR: unexpected status 429 {reason}: {body}, url: u");
        let refusal = refusal_of(&codex, &quit(&line, &[])).unwrap();
        let full = format!("ERROR: unexpected status 429 {reason}");
        assert_eq!(
            refusal.said.trim_end_matches(':'),
            full.chars().take(200).collect::<String>()
        );
        assert!(refusal.said.contains(said));
        assert_eq!(refusal.hint, None, "{line}");
    }
    let bare = quit(
        "ERROR: unexpected status 429 <html>try again in 99s</html>",
        &[],
    );
    let refusal = refusal_of(&codex, &bare).unwrap();
    assert_eq!(
        (refusal.said.as_str(), refusal.hint),
        ("ERROR: unexpected status 429", None)
    );
}

/// A paged 429 yields to a genuine 402 beside it, in either order, and paces beside a server's
/// fault; a Codex 4xx whose body is an `<error>` document refuses the model.
#[test]
fn a_paged_429_yields_to_a_real_402_and_paces_beside_a_500() {
    let paged = r#"{"type":"error","error":{"message":"m","status":429,"response":{"body":"<html>x</html>"}}}"#;
    let event = |status: u16| {
        format!(
            r#"{{"type":"error","error":{{"message":"no","status":{status},"response":{{"body":"{{}}"}}}}}}"#
        )
    };
    let codex_paged = "ERROR: unexpected status 429 Reason: <html>x</html>";
    let codex_line = |status: u16| format!("ERROR: unexpected status {status} Reason: no");
    for (status, stops) in [(402, true), (500, false)] {
        let (real, line) = (event(status), codex_line(status));
        for (kind, (outcome, marks)) in [
            (OpenCode, opencode_said(&format!("{paged}\n{real}"))),
            (OpenCode, opencode_said(&format!("{real}\n{paged}"))),
            (
                Codex,
                (quit(&format!("{codex_paged}\n{line}"), &[]), Vec::new()),
            ),
            (
                Codex,
                (quit(&format!("{line}\n{codex_paged}"), &[]), Vec::new()),
            ),
        ] {
            let h = host(kind);
            assert_eq!(
                crate::run::outcome::stops(&h, outcome.as_ref().unwrap_err()),
                stops
            );
            assert_eq!(refusal_of(&h, &outcome).is_none(), stops, "{outcome:?}");
            let got = judged(&h, &outcome, &marks);
            assert_eq!(
                matches!(got, Judged::Limit(_)),
                stops,
                "{outcome:?}: {got:?}"
            );
            assert_eq!(
                matches!(got, Judged::Said(_)),
                !stops,
                "{outcome:?}: {got:?}"
            );
        }
    }
    let refused = quit(
        "ERROR: unexpected status 403 Forbidden: <error>x</error>",
        &[],
    );
    assert!(matches!(
        judged(&host(Codex), &refused, &[]),
        Judged::Refused(_)
    ));
}

/// Codex's `<error>` document keeps its own words though a comment before its root names `<html>`.
#[test]
fn a_codex_error_document_is_read_past_a_comment_that_names_html() {
    for body in [
        "<!-- <html> --><error>You've hit your usage limit</error>",
        "\n<!-- <html> --><error>You've hit your usage limit</error>",
        "\n<!--\n<html>\n-->\n<error>\nYou've hit your usage limit\n</error>",
    ] {
        let line = format!("ERROR: unexpected status 400 Bad Request: {body}, url: u");
        let got = judged(&host(Codex), &quit(&line, &[]), &[]);
        assert!(matches!(got, Judged::Limit(_)), "{body}: {got:?}");
    }
    // A page after the document is still a page: its words stop nothing.
    let paged = "ERROR: unexpected status 400 Bad Request: <error>x</error>, url: u\n<html>You've hit your usage limit</html>";
    let got = judged(&host(Codex), &quit(paged, &[]), &[]);
    assert!(matches!(got, Judged::Noted(_)), "{got:?}");
}

/// Pi's failed answer, the status and the raw body, in each of its channels.
fn pi_said(status: u16, body: &str) -> [Result<AgentReply, AgentError>; 2] {
    let text = format!("{status} {body}");
    [quit("", std::slice::from_ref(&text)), quit(&text, &[])]
}

/// A document whose root is `<error>` is the provider's answer, on Pi's status line or after it.
#[test]
fn pi_reads_the_status_before_an_error_document() {
    let pi = host(Pi);
    for body in [
        "<error>x</error>",
        "<?xml version=\"1.0\"?><Error>x</Error>",
        "<?xml version=\"1.0\"?>\n<Error>\n<Code>x</Code>\n</Error>",
        "<?xml version=\"1.0\"?>\r\n<Error>x</Error>",
        "<!-- gw --><error>x</error>",
        "<!--\ngw\n-->\n<error>x</error>",
    ] {
        for refused in pi_said(402, body) {
            assert!(
                crate::run::outcome::stops(&pi, refused.as_ref().unwrap_err()),
                "{body}"
            );
            let got = judged(&pi, &refused, &[]);
            assert!(matches!(got, Judged::Limit(_)), "{body}: {got:?}");
        }
        for refused in pi_said(403, body) {
            let got = judged(&pi, &refused, &[]);
            assert!(matches!(got, Judged::Refused(_)), "{body}: {got:?}");
        }
        for refused in pi_said(429, body) {
            assert!(refusal_of(&pi, &refused).is_some(), "{body}");
        }
    }
}

/// An HTML page and any other markup after Pi's status are no answer of the provider's.
#[test]
fn pi_reads_no_status_before_any_other_markup() {
    let pi = host(Pi);
    for body in [
        "<html><error>x</error></html>",
        "<?xml version=\"1.0\"?><html><error>x</error></html>",
        "<?xml version=\"1.0\"?>\n<html>\n<error>x</error>\n</html>",
        "<?xml version=\"1.0\"?>\n<html>x</html>\n<error>x</error>",
        "<?xml version=\"1.0\"?>\n<!DOCTYPE html>\n<html>x</html>",
        "<?xml version=\"1.0\"?>",
        "<!-- gw --><html>x</html>",
        "<!--\n<error>x</error>\n-->\n<html>x</html>",
        "<center>x</center>",
        "<center>\n<error>x</error>\n</center>",
        "<errors>x</errors>",
        // The next status that opens markup of its own ends the body before it.
        "<!-- cut\n500 <center>x</center> -->\n<error>x</error>",
    ] {
        for status in [402, 403] {
            for page in pi_said(status, body) {
                assert!(
                    !crate::run::outcome::stops(&pi, page.as_ref().unwrap_err()),
                    "{status} {body}"
                );
                let got = judged(&pi, &page, &[]);
                assert!(matches!(got, Judged::Noted(_)), "{status} {body}: {got:?}");
            }
        }
    }
}

/// A comment cut short before its close hides no later answer of Pi's.
#[test]
fn pi_reads_an_error_document_after_a_comment_cut_short() {
    let refused = quit("500 <!-- cut\n402 <!-- gw -->\n<error>x</error>", &[]);
    let got = judged(&host(Pi), &refused, &[]);
    assert!(matches!(got, Judged::Limit(_)), "{got:?}");
}
