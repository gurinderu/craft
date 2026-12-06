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
