//! The marks an error event carries apart from its words for a refusal of the account's balance or
//! quota (realm @nick/craft, node #639).

use super::*;

/// `opencode run --format json` 2.4.3's error events against a stand-in provider answering 402
/// `insufficient_balance_error`, 429 `insufficient_quota` and 500, one per run, as it printed them.
const PRINTED: &str = include_str!("fixtures/provider-errors-2.4.3.jsonl");

/// The error OpenCode 2.2.7 kept in its session store for a task of a craft run on a `deepseek` model refused
/// for its balance (`~/.local/share/opencode/opencode.db`, run `1795546808-1491547`), as an event.
const STORED: &str = r#"{"type":"error","error":{"type":"provider.quota","message":"Insufficient Balance (request_id: a18fed57-174d-4a39-9e4e-32b69cf6e4e3)","status":402,"response":{"body":"{\"error\":{\"message\":\"Insufficient Balance (request_id: a18fed57-174d-4a39-9e4e-32b69cf6e4e3)\",\"type\":\"insufficient_balance_error\",\"param\":null,\"code\":\"invalid_request_error\"}}"}}}"#;

#[test]
fn a_402_and_a_quota_error_are_said_after_the_words() {
    assert_eq!(
        read(PRINTED).errors,
        [
            format!("Insufficient Balance ({STATUS_402}; {QUOTA})"),
            format!(
                "You exceeded your current quota, please check your plan and billing details. ({STATUS_429}; {QUOTA})"
            ),
            "upstream exploded".to_owned(),
        ]
    );
    assert_eq!(
        read(STORED).errors,
        [format!(
            "Insufficient Balance (request_id: a18fed57-174d-4a39-9e4e-32b69cf6e4e3) ({STATUS_402}; {QUOTA})"
        )]
    );
}

#[test]
fn a_1x_402_is_marked_from_its_status_code_and_a_bare_quota_type_is_not_said_twice() {
    let out = concat!(
        r#"{"type":"error","error":{"name":"APIError","data":{"message":"Payment required","statusCode":402}}}"#,
        "\n",
        r#"{"type":"error","error":{"type":"provider.quota"}}"#,
        "\n",
        r#"{"type":"error","error":{"type":"provider.auth","message":"unauthorized","status":401}}"#,
    );
    assert_eq!(
        read(out).errors,
        [
            format!("Payment required ({STATUS_402})"),
            QUOTA.to_owned(),
            "unauthorized".to_owned(),
        ]
    );
}
