//! The loop against a provider that refuses for the account's balance or quota, or fails another
//! way, in the host's own words (realm @nick/craft, node #639): BALANCE says Codex's own 402 line
//! on stderr, BALANCE-EVENT opencode's error event for it on stdout and BALANCE-PI pi's failed
//! final message; QUOTES-BALANCE has the agent's own output quote the same words before an
//! ordinary failure; PROVIDER says Codex's own error line for a provider's 500, PROVIDER-EVENT
//! opencode's event for it; PER-MINUTE-EVENT and PER-MINUTE-PI say a free tier's per-minute quota
//! on a 429 in opencode's and pi's words, its wait cut to 10 ms.

use super::*;

/// codex-cli 0.172.0's own line for a 402 (observed against a stand-in provider).
pub(super) const CODEX_402: &str = "ERROR: unexpected status 402 Payment Required: Insufficient Balance, url: http://127.0.0.1:18402/v1/responses";
/// opencode 2.4.3's error event for it.
pub(super) const OPENCODE_402: &str = r#"{"type":"error","error":{"type":"provider.quota","message":"Insufficient Balance","status":402}}"#;
/// pi 1.7.0's final message for it: it exits 0.
pub(super) const PI_402: &str = r#"{"type":"message_end","message":{"role":"assistant","content":[],"stopReason":"error","errorMessage":"402: {\"message\":\"Insufficient Balance\",\"type\":\"insufficient_balance_error\"}"}}"#;
/// codex-cli 0.172.0's own line for a provider's 500, after its reconnects.
pub(super) const CODEX_500: &str =
    "ERROR: We’re currently experiencing high demand, which may cause temporary errors.";
/// opencode 2.4.3's error event for it, after its retries.
pub(super) const OPENCODE_500: &str = r#"{"type":"error","error":{"type":"provider.internal","message":"upstream exploded","status":500}}"#;

/// opencode 2.4.3's error event for a free tier's per-minute quota: typed `provider.quota`, a 429,
/// its words those of openai's `insufficient_quota`, no balance code in its body.
pub(super) const OPENCODE_PER_MINUTE: &str = r#"{"type":"error","error":{"type":"provider.quota","message":"You exceeded your current quota, please check your plan and billing details. Please retry in 0.01s.","status":429,"response":{"body":"{\"error\": {\"code\": 429, \"status\": \"RESOURCE_EXHAUSTED\"}}"}}}"#;
/// pi 1.7.0's final message for the same: it exits 0.
pub(super) const PI_PER_MINUTE: &str = r#"{"type":"message_end","message":{"role":"assistant","content":[],"stopReason":"error","errorMessage":"429: {\"code\":429,\"message\":\"You exceeded your current quota, please check your plan and billing details. Please retry in 0.01s.\",\"status\":\"RESOURCE_EXHAUSTED\"}"}}"#;

const BALANCE: &str = "the provider refused for its account's balance or quota: ";

/// A run of `kind` whose first task meets `word`, one task at a time: what its first submit said.
async fn first_submit(kind: HostKind, word: &'static str) -> (Bench, Said) {
    let mut bench = Bench::new(kind);
    bench.concurrency = 1;
    let fake = bench.fake(vec![Spec("a", word, None), Spec("b", "do b", None)]);
    bench.drive(&fake).await;
    let said = fake.submits.borrow()[0].clone();
    (bench, said)
}

#[tokio::test]
async fn a_refusal_for_the_balance_starts_no_other_task_and_the_submit_stops_the_run_naming_it() {
    for (kind, word, line) in [
        (HostKind::Codex, "BALANCE", CODEX_402.to_owned()),
        (
            HostKind::OpenCode,
            "BALANCE-EVENT",
            "Insufficient Balance (status 402; provider.quota)".to_owned(),
        ),
        (
            HostKind::Pi,
            "BALANCE-PI",
            r#"402: {"message":"Insufficient Balance","type":"insufficient_balance_error"}"#
                .to_owned(),
        ),
    ] {
        let (bench, said) = first_submit(kind, word).await;
        assert_eq!(
            said.limit.as_deref(),
            Some(format!("{BALANCE}{line}").as_str()),
            "{kind:?}"
        );
        assert_eq!(said.agents, 1, "{kind:?}");
        assert_eq!(
            bench.calls().iter().filter(|c| c.contains("do b")).count(),
            0,
            "{kind:?}: no other task is started"
        );
    }
}

#[tokio::test]
async fn the_same_words_in_the_agent_s_own_output_are_an_ordinary_failure() {
    let (bench, said) = first_submit(HostKind::Codex, "QUOTES-BALANCE").await;
    assert_eq!(said.limit, None);
    assert!(said.host_errors.is_empty(), "{:?}", said.host_errors);
    assert_eq!(said.died, ["a=boom"]);
    assert_eq!(
        bench.calls().iter().filter(|c| c.contains("do b")).count(),
        1
    );
}

#[tokio::test]
async fn another_provider_error_reaches_the_binary_by_its_task() {
    for (kind, word, line) in [
        (HostKind::Codex, "PROVIDER", CODEX_500),
        (
            HostKind::OpenCode,
            "PROVIDER-EVENT",
            "upstream exploded (status 500)",
        ),
    ] {
        let (_bench, said) = first_submit(kind, word).await;
        assert_eq!(said.limit, None, "{kind:?}");
        assert_eq!(said.host_errors, [format!("a={line}")], "{kind:?}");
    }
}

/// A free tier's per-minute quota on a 429, in the words openai's `insufficient_quota` shares and
/// with no balance sign, is paced as a refusal for the rate — asked again in its round, no attempt
/// spent — and stops nothing (realm @nick/craft, nodes #639, #889).
#[tokio::test]
async fn a_per_minute_quota_is_paced_and_stops_nothing() {
    for (kind, word) in [
        (HostKind::OpenCode, "PER-MINUTE-EVENT"),
        (HostKind::Pi, "PER-MINUTE-PI"),
    ] {
        let mut bench = Bench::new(kind);
        bench.concurrency = 1;
        let fake = bench.fake(vec![Spec("a", word, None), Spec("b", "do b", None)]);
        bench.drive(&fake).await;
        let submits = fake.submits.borrow();
        assert!(
            submits.iter().all(|s| s.limit.is_none()),
            "{kind:?}: {submits:?}"
        );
        // Its free asks in its first round: asked four times before the first submit's failure.
        let asked = bench.calls().iter().filter(|c| c.contains(word)).count();
        assert!(asked >= 4, "{kind:?}: asked {asked} times");
        assert_eq!(bench.answer("b"), json!({"answer": "ok"}), "{kind:?}");
    }
}
