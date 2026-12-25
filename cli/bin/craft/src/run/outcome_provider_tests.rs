//! A delegated task's failure for the account's balance stops the run, and one for a per-minute
//! quota does not (realm @nick/craft, node #639).

use super::*;

const BALANCE_FAILED: &str = "the child session failed (provider.quota): Insufficient Balance (request_id: a18fed57-174d-4a39-9e4e-32b69cf6e4e3)";
const PER_MINUTE_FAILED: &str = "the child session failed (provider.quota): You exceeded your current quota, please check your plan and billing details. Please retry in 27.6s.";

fn delegated(subtype: &str) -> AgentError {
    AgentError::Failed {
        subtype: subtype.into(),
    }
}

#[test]
fn a_delegated_balance_refusal_stops_the_run_naming_it() {
    let e = delegated(BALANCE_FAILED);
    assert!(stops(&host(HostKind::OpenCode), &e));
    assert_eq!(
        quit_or(HostKind::OpenCode, e),
        Outcome::Limit(format!(
            "{}provider.quota: Insufficient Balance (request_id: a18fed57-174d-4a39-9e4e-32b69cf6e4e3)",
            crate::run::provider::BALANCE
        ))
    );
}

#[test]
fn a_delegated_per_minute_quota_stops_nothing_and_is_named() {
    let e = delegated(PER_MINUTE_FAILED);
    assert!(!stops(&host(HostKind::OpenCode), &e));
    let o = quit_or(HostKind::OpenCode, e);
    let Outcome::Unanswered { wrote, .. } = o else {
        panic!("{o:?}")
    };
    assert!(
        wrote
            .as_deref()
            .is_some_and(|w| w.starts_with("provider.quota: You exceeded your current quota")),
        "{wrote:?}"
    );
}

/// opencode 2.4.3's error event for each account cap its classifier names, as `opencode run
/// --format json` printed it against a stand-in provider answering the cap's body, one per line in
/// this order: `FreeUsageLimitError`, `BudgetLimitError`, `BudgetLimitError` with `"coverage":
/// "models"`, `GoUsageLimitError`, `CreditLimitExceeded`, a 400 `billing_error`,
/// `usage_not_included`, "Your package has expired", "Your plan does not yet include this model"
/// and "Monthly budget exceeded" (realm @nick/craft, node #639).
const CAPS: &str =
    include_str!("../../../../crates/craft-agent/src/opencode/fixtures/account-caps-2.4.3.jsonl");

/// What a run takes of one failure: the usage limit's stop, the balance's, or none.
#[derive(Debug, PartialEq, Eq)]
enum Took {
    UsageLimit(String),
    Balance(String),
    Paced,
}

fn took(make: impl Fn() -> AgentError) -> Took {
    let opencode = host(HostKind::OpenCode);
    let stopped = stops(&opencode, &make());
    let paced = crate::run::rate::refusal_of(&opencode, &Err(make())).is_some();
    let o = quit_or(HostKind::OpenCode, make());
    let Outcome::Limit(text) = o else {
        assert!(!stopped && paced, "{o:?}");
        return Took::Paced;
    };
    assert!(stopped, "{text}");
    let cause = crate::run::provider::stop_cause(&text);
    if let Some(line) = text.strip_prefix(crate::run::provider::BALANCE) {
        assert_eq!(cause, text);
        return Took::Balance(line.to_owned());
    }
    assert_eq!(cause, format!("usage limit reached ({text})"));
    Took::UsageLimit(text)
}

fn event(line: &str) -> AgentError {
    let read = craft_agent::opencode::stream::read(line);
    AgentError::Quit {
        code: Some(1),
        stderr: String::new(),
        stdout: read.errors.join("\n"),
        errors: read.errors,
        marks: read.marks,
        spent: Box::default(),
    }
}

/// The caps that reset stop as the usage limit, named so and resumed after the reset; the caps no
/// wait cures stop as a refusal for the balance; a budget "exceeded" on a 429 is paced.
#[test]
fn each_account_cap_takes_the_stop_its_real_wording_names() {
    let usage = |s: &str| Took::UsageLimit(s.to_owned());
    let balance = |s: &str| Took::Balance(s.to_owned());
    let expected = [
        usage(
            "Free usage limit reached. Connect a provider or subscribe to OpenCode Go to keep going, or switch models. (status 429; provider.free-limit)",
        ),
        usage(
            "Workspace usage limit reached. Model use is paused until the limit resets. (status 429; provider.budget-limit)",
        ),
        usage(
            "You've reached the spend limit for this model. Switch models to keep going. (status 429; provider.model-budget-limit)",
        ),
        usage(
            "OpenCode Go weekly usage limit reached. Switch to a free model, or turn on Extra Usage on the Go page in OpenCode Console to keep going. (status 429; provider.go-limit)",
        ),
        balance("Credit limit exceeded (status 429; provider.quota; creditlimitexceeded)"),
        balance(
            "Your credit balance is too low to access the API (status 400; provider.quota; billing_error)",
        ),
        balance("Usage not included in your plan (status 429; provider.quota; usage_not_included)"),
        balance("Your package has expired (status 429; provider.quota)"),
        balance("Your plan does not yet include this model (status 429; provider.quota)"),
        Took::Paced,
    ];
    let lines: Vec<&str> = CAPS.lines().collect();
    assert_eq!(lines.len(), expected.len());
    for (line, want) in lines.into_iter().zip(expected) {
        assert_eq!(took(|| event(line)), want, "{line}");
    }
}

/// A delegated child's error for the same caps, as the opencode plugin words it.
#[test]
fn a_delegated_account_cap_takes_the_same_stop() {
    let spend = "the child session failed (provider.model-budget-limit; status 429; BudgetLimitError): You've reached the spend limit for this model. Switch models to keep going.";
    assert!(matches!(took(|| delegated(spend)), Took::UsageLimit(_)));
    let free = "the child session failed (provider.free-limit; status 429; FreeUsageLimitError): Free usage limit reached. Connect a provider or subscribe to OpenCode Go to keep going, or switch models.";
    assert!(matches!(took(|| delegated(free)), Took::UsageLimit(_)));
    // A 1.x child's error is typed by its name: the spend limit is read by its code alone.
    let spend_1x = "the child session failed (APIError; status 429; BudgetLimitError): You've reached the spend limit for this model. Switch models to keep going.";
    assert!(matches!(took(|| delegated(spend_1x)), Took::UsageLimit(_)));
    let credit = "the child session failed (provider.quota; status 429; CreditLimitExceeded): Credit limit exceeded";
    assert!(matches!(took(|| delegated(credit)), Took::Balance(_)));
}

/// The opencode plugin's own messages for a failed child (`integrations/opencode/plugin/
/// child-failure-cases.json`, held to the plugin's output by its tests), each taking its stop.
#[test]
fn the_plugin_s_messages_take_the_stops_their_cases_name() {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../integrations/opencode/plugin/child-failure-cases.json");
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    assert_eq!(cases.len(), 14);
    for case in cases {
        let message = case["message"].as_str().unwrap().to_owned();
        let stop = case["stop"].as_str().unwrap();
        if stop == "none" {
            // An ordinary provider error: no stop, no pace, its words named in the task's failure.
            let opencode = host(HostKind::OpenCode);
            let e = delegated(&message);
            assert!(!stops(&opencode, &e), "{message}");
            assert!(
                crate::run::rate::refusal_of(&opencode, &Err(delegated(&message))).is_none(),
                "{message}"
            );
            let words = message.strip_prefix("the child session failed (").unwrap();
            let words = words.replacen("): ", ": ", 1);
            assert_eq!(crate::run::provider::reported(&opencode, &e), Some(words));
            continue;
        }
        let got = took(|| delegated(&message));
        let matched = match stop {
            "paced" => got == Took::Paced,
            "balance" => matches!(got, Took::Balance(_)),
            "usage" => matches!(got, Took::UsageLimit(_)),
            other => panic!("{other}"),
        };
        assert!(matched, "{message}: {got:?}, not {stop}");
    }
}

fn assert_unanswered(kind: HostKind, e: AgentError, label: &str) {
    assert!(!stops(&host(kind), &e), "{label}");
    assert!(
        matches!(quit_or(kind, e), Outcome::Unanswered { .. }),
        "{label}"
    );
}

/// A page with no status line or mark beside it, alone in each channel of a failed exit.
fn paged_in_each_channel() -> [AgentError; 3] {
    let page = "<html><body>You've hit your usage limit. Not logged in.</body></html>";
    [
        quit(page, "", &[]),
        quit("", page, &[]),
        quit("", "", &[page]),
    ]
}

/// OpenCode direct-stream and delegated proxy HTML pages containing usage-limit or login wording
/// never stop normal runs as `Outcome::Limit` or `Outcome::Login` (realm @nick/craft, node #1001).
#[test]
fn opencode_proxy_html_pages_never_trigger_normal_run_limit_or_login_stops() {
    for line in [
        r#"{"type":"error","error":{"type":"provider.budget-limit","message":"You've hit your usage limit. Not logged in.","status":402,"response":{"body":"<!DOCTYPE html><html><body>Proxy</body></html>"}}}"#,
        r#"{"type":"error","error":{"type":"provider.quota","message":"You've hit your usage limit","status":402,"response":{"body":"<html><body>Not logged in</body></html>"}}}"#,
    ] {
        assert_unanswered(HostKind::OpenCode, event(line), line);
    }

    let direct_mark_only = AgentError::Quit {
        code: Some(1),
        stderr: String::new(),
        stdout: "You've hit your usage limit. Not logged in.".into(),
        errors: vec!["You've hit your usage limit. Not logged in.".into()],
        marks: vec![craft_agent::opencode::stream::Marks {
            status: Some(402),
            kind: "provider.quota".into(),
            page: true,
        }],
        spent: Box::default(),
    };
    assert_unanswered(HostKind::OpenCode, direct_mark_only, "Marks { page: true }");
    for e in paged_in_each_channel() {
        let label = format!("{e:?}");
        assert_unanswered(HostKind::OpenCode, e, &label);
    }

    for subtype in [
        "the child session failed (provider.quota; status 402; page): You've hit your usage limit. Not logged in.",
        "the child session failed (provider.budget-limit; status 402; page): You've hit your usage limit",
        "the child session failed (provider.quota; status 402): <!DOCTYPE html><html><body>You've hit your usage limit</body></html>",
        "the child session failed (provider.quota; status 402; page): You've hit your usage limit (tried once more alone: the child session failed (provider.internal; status 503): bad gateway)",
    ] {
        assert_unanswered(HostKind::OpenCode, delegated(subtype), subtype);
    }
}

/// Codex multi-line HTML pages and Pi HTML proxy pages never trigger normal-run limit or login
/// stops, while genuine non-page limits and missing-login failures still stop (realm @nick/craft,
/// node #1001).
#[test]
fn codex_and_pi_proxy_html_pages_never_stop_while_genuine_limits_and_logins_still_stop() {
    for stderr in [
        "ERROR: unexpected status 402 Payment Required: You've hit your usage limit\n<!DOCTYPE html><html><body>Not logged in</body></html>",
        "ERROR: unexpected status 402 Payment Required:\n<!DOCTYPE html>\n<html><body>You've hit your usage limit\nNot logged in</body></html>",
        "ERROR: unexpected status 402 Payment Required: You've hit your usage limit\n<!DOCTYPE html><html><body>Not logged in</body></html>\nERROR: unexpected status 503 Service Unavailable: upstream busy, url: https://x",
    ] {
        assert_unanswered(HostKind::Codex, quit(stderr, "", &[]), stderr);
    }
    for e in paged_in_each_channel() {
        let label = format!("{e:?}");
        assert_unanswered(HostKind::Codex, e, &label);
    }

    for html in [
        "503 <html><body>You've hit your usage limit. No API key found for openai.</body></html>",
        "<!doctype html><html><body>Not logged in. You've hit your usage limit.</body></html>",
    ] {
        assert_unanswered(HostKind::Pi, quit(html, "", &[]), html);
        assert_unanswered(HostKind::Pi, quit("", html, &[html]), html);
    }

    let codex = host(HostKind::Codex);
    let codex_limit = quit(
        "ERROR: You've hit your usage limit. Try again in 3 hours.",
        "",
        &[],
    );
    assert!(stops(&codex, &codex_limit));
    assert!(matches!(
        quit_or(HostKind::Codex, codex_limit),
        Outcome::Limit(_)
    ));

    let codex_login = quit(
        "ERROR: unexpected status 401 Unauthorized: Missing bearer or basic authentication in header, url: x",
        "",
        &[],
    );
    assert!(stops(&codex, &codex_login));
    assert!(matches!(
        quit_or(HostKind::Codex, codex_login),
        Outcome::Login(_)
    ));

    let pi = host(HostKind::Pi);
    let pi_login = quit("No API key found for openai.", "", &[]);
    assert!(stops(&pi, &pi_login));
    assert!(matches!(quit_or(HostKind::Pi, pi_login), Outcome::Login(_)));
}
