//! The marks an error event carries apart from its words for a refusal of the account's balance or
//! quota (realm @nick/craft, node #639).

use super::*;

/// `opencode run --format json` 2.4.3's error events against a stand-in provider answering 402
/// `insufficient_balance_error`, 429 `insufficient_quota` and 500, one per run, as it printed them.
const PRINTED: &str = include_str!("fixtures/provider-errors-2.4.3.jsonl");

/// The same against a stand-in answering a 429 in the words of a free tier's per-minute quota,
/// "You exceeded your current quota … Please retry in 27.6s.", with no balance code — its native
/// body, then wrapped in a list as an OpenAI-compatible endpoint does. opencode 2.4.3 types both
/// `provider.quota`: its own words name no balance.
const PER_MINUTE: &str = include_str!("fixtures/provider-quota-429-2.4.3.jsonl");

/// The error OpenCode 2.2.7 kept in its session store for a task of a craft run on a `deepseek`
/// model refused for its balance (`~/.local/share/opencode/opencode.db`, run `1795546808-1491547`),
/// as an event.
const STORED: &str = r#"{"type":"error","error":{"type":"provider.quota","message":"Insufficient Balance (request_id: a18fed57-174d-4a39-9e4e-32b69cf6e4e3)","status":402,"response":{"body":"{\"error\":{\"message\":\"Insufficient Balance (request_id: a18fed57-174d-4a39-9e4e-32b69cf6e4e3)\",\"type\":\"insufficient_balance_error\",\"param\":null,\"code\":\"invalid_request_error\"}}"}}}"#;

#[test]
fn a_402_a_quota_type_and_a_balance_code_are_said_after_the_words() {
    assert_eq!(
        read(PRINTED).errors,
        [
            format!("Insufficient Balance ({STATUS_402}; {QUOTA}; insufficient_balance_error)"),
            format!(
                "You exceeded your current quota, please check your plan and billing details. ({STATUS_429}; {QUOTA}; insufficient_quota)"
            ),
            "upstream exploded (status 500)".to_owned(),
        ]
    );
    assert_eq!(
        read(STORED).errors,
        [format!(
            "Insufficient Balance (request_id: a18fed57-174d-4a39-9e4e-32b69cf6e4e3) ({STATUS_402}; {QUOTA}; insufficient_balance_error)"
        )]
    );
}

#[test]
fn a_per_minute_quota_s_429_carries_no_balance_code() {
    let errors = read(PER_MINUTE).errors;
    assert_eq!(errors.len(), 2, "{errors:?}");
    for e in &errors {
        assert!(e.ends_with(&format!(" ({STATUS_429}; {QUOTA})")), "{e}");
        assert!(e.contains("Please retry in 27.6s."), "{e}");
        assert!(!e.contains("insufficient"), "{e}");
    }
}

#[test]
fn a_1x_402_and_balance_code_are_marked_from_its_data_and_a_bare_quota_type_is_not_said_twice() {
    let out = concat!(
        r#"{"type":"error","error":{"name":"APIError","data":{"message":"Payment required","statusCode":402}}}"#,
        "\n",
        r#"{"type":"error","error":{"name":"APIError","data":{"message":"quota","statusCode":429,"responseBody":"{\"error\":{\"code\":\"insufficient_quota\",\"type\":\"insufficient_quota\"}}"}}}"#,
        "\n",
        r#"{"type":"error","error":{"type":"provider.quota"}}"#,
        "\n",
        r#"{"type":"error","error":{"type":"provider.auth","message":"unauthorized","status":401,"response":{"body":"not json"}}}"#,
    );
    assert_eq!(
        read(out).errors,
        [
            format!("Payment required ({STATUS_402})"),
            format!("quota ({STATUS_429}; insufficient_quota)"),
            QUOTA.to_owned(),
            "unauthorized (status 401)".to_owned(),
        ]
    );
}

/// opencode 2.4.3's events for the account caps its classifier names (observed against a stand-in;
/// realm @nick/craft, node #639): the caps that reset are marked by their type alone, never by a
/// balance code — `GoUsageLimitError` among them —; the caps no wait cures by their code.
const CAPS: &str = include_str!("fixtures/account-caps-2.4.3.jsonl");

#[test]
fn a_usage_cap_is_marked_by_its_type_and_a_balance_cap_by_its_code() {
    let errors = read(CAPS).errors;
    let marks: Vec<&str> = errors
        .iter()
        .map(|e| {
            e.rsplit_once(" (")
                .map_or("", |(_, m)| m.trim_end_matches(')'))
        })
        .collect();
    assert_eq!(
        marks,
        [
            "status 429; provider.free-limit",
            "status 429; provider.budget-limit",
            "status 429; provider.model-budget-limit",
            "status 429; provider.go-limit",
            "status 429; provider.quota; creditlimitexceeded",
            "status 400; provider.quota; billing_error",
            "status 429; provider.quota; usage_not_included",
            "status 429; provider.quota",
            "status 429; provider.quota",
            "status 429; provider.quota",
        ]
    );
    for code in [
        "freeusagelimiterror",
        "budgetlimiterror",
        "gousagelimiterror",
    ] {
        assert!(!BALANCE_CODES.contains(&code), "{code}");
    }
}

/// A balance code is read from a body wrapped in a list, from its first item, and from a body whose
/// error is at its top (realm @nick/craft, node #639).
#[test]
fn a_balance_code_is_read_from_a_listed_body_and_from_one_at_its_top() {
    let out = concat!(
        r#"{"type":"error","error":{"type":"provider.quota","message":"m","status":429,"response":{"body":"[{\"error\":{\"type\":\"insufficient_quota\"}},{\"error\":{\"type\":\"usage_not_included\"}}]"}}}"#,
        "\n",
        r#"{"type":"error","error":{"type":"provider.quota","message":"m","status":429,"response":{"body":"{\"type\":\"usage_not_included\",\"message\":\"m\"}"}}}"#,
    );
    assert_eq!(
        read(out).errors,
        [
            format!("m ({STATUS_429}; {QUOTA}; insufficient_quota)"),
            format!("m ({STATUS_429}; {QUOTA}; usage_not_included)"),
        ]
    );
}

/// Each error event's status and type are kept beside its words, read from the event itself, never
/// from a number or type its words quote (realm @nick/craft, node #923).
#[test]
fn an_error_s_status_and_type_are_kept_from_the_event_not_its_words() {
    let out = concat!(
        r#"{"type":"error","error":{"type":"provider.no-route","message":"upstream said status 404 (provider.invalid-request)","status":502}}"#,
        "\n",
        r#"{"type":"error","error":{"name":"APIError","data":{"message":"m","statusCode":403}}}"#,
        "\n",
        r#"{"type":"error","error":{"message":"Upstream error (status 404)"}}"#,
    );
    let marks = read(out).marks;
    assert_eq!(
        marks,
        [
            Marks {
                status: Some(502),
                kind: "provider.no-route".into(),
                page: false,
            },
            Marks {
                status: Some(403),
                kind: String::new(),
                page: false,
            },
            Marks::default(),
        ]
    );
}

/// A page under the body — 2.4.3's `error.response.body` or 1.x's `data.responseBody` — is marked
/// whatever its case and the whitespace before it; a JSON or text body is not.
#[test]
fn a_page_the_provider_s_body_holds_is_marked() {
    let out = concat!(
        r#"{"type":"error","error":{"type":"provider.auth","message":"Provider request failed with HTTP 403 (POST u)","status":403,"response":{"body":"\n  <!DOCTYPE html><html></html>"}}}"#,
        "\n",
        r#"{"type":"error","error":{"name":"APIError","data":{"message":"Forbidden","statusCode":403,"responseBody":"<HTML><BODY>x</BODY></HTML>"}}}"#,
        "\n",
        r#"{"type":"error","error":{"type":"provider.auth","message":"m","status":401,"response":{"body":"{\"error\":\"<html> in a JSON string\"}"}}}"#,
        "\n",
        r#"{"type":"error","error":{"message":"m","status":404,"response":{"body":"not found: <html>"}}}"#,
    );
    let s = read(out);
    let pages: Vec<bool> = s.marks.iter().map(|m| m.page).collect();
    assert_eq!(pages, [true, true, false, false]);
    // A page's status is not said after its words, in either shape.
    assert_eq!(
        s.errors,
        [
            "Provider request failed with HTTP 403 (POST u)",
            "Forbidden",
            "m (status 401)",
            "m (status 404)",
        ]
    );
    // Any markup first is a page — an XML prolog, a comment, a bare `<head>`, a byte-order mark
    // before it —; a JSON body never opens with `<`.
    for body in [
        "<?xml version=\"1.0\"?><html></html>",
        "<!-- cf --><html></html>",
        " <head><title>403</title></head>",
        "\u{feff}<html></html>",
        "\u{feff} \n<p>x</p>",
    ] {
        assert!(is_page(body), "{body:?}");
    }
    for body in ["", "  ", "\u{feff}{\"a\":1}", "text <html>"] {
        assert!(!is_page(body), "{body:?}");
    }
    // A 402 HTML proxy page marks `page: true` and keeps its message words without appending
    // `status 402` or `provider.quota`, so normal runs do not stop as a balance refusal (#1001).
    let page_402 = r#"{"type":"error","error":{"type":"provider.quota","message":"Provider request failed with HTTP 402 (POST https://api.example/v1/messages)","status":402,"response":{"body":"<!DOCTYPE html><html><head><title>402</title></head><body>proxy</body></html>"}}}"#;
    let s = read(page_402);
    assert_eq!(
        s.marks,
        [Marks {
            status: Some(402),
            kind: "provider.quota".into(),
            page: true,
        }]
    );
    assert_eq!(
        s.errors,
        ["Provider request failed with HTTP 402 (POST https://api.example/v1/messages)"]
    );
}

/// A document whose root is `<error>` is the provider's own answer, not a page, whatever precedes
/// the root: its status is said as any other's.
#[test]
fn an_error_document_is_the_provider_s_answer_and_no_page() {
    for body in [
        "<error>x</error>",
        " \u{feff}<Error code=\"1\"/>",
        "<?xml version=\"1.0\"?>\n<Error><Code>X</Code></Error>",
        "<!-- a --> <?xml version=\"1.0\"?><!--\n<html>\n--><ERROR>x</ERROR>",
        "<error",
    ] {
        assert!(!is_page(body), "{body:?}");
    }
    for body in [
        "<errors>x</errors>",
        "<error-page>x</error-page>",
        "<?xml version=\"1.0\"?><html><error>x</error></html>",
        "<!-- a --><html><!-- b --><error>x</error></html>",
        "<!-- <error>x</error>",
        "<?xml version=\"1.0\"",
        "<?xml version=\"1.0\"?>",
        "<p><error>x</error></p>",
    ] {
        assert!(is_page(body), "{body:?}");
    }
    let s = read(
        r#"{"type":"error","error":{"type":"provider.quota","message":"HTTP 402","status":402,"response":{"body":"<?xml version=\"1.0\"?><Error>x</Error>"}}}"#,
    );
    assert_eq!(s.errors, ["HTTP 402 (status 402; provider.quota)"]);
    assert!(!s.marks[0].page);
}
