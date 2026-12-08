use super::*;
use serde_json::{Value, json};

const REAL: &str = include_str!("../../tests/fixtures/reply-success.json");

fn real_with(edit: impl FnOnce(&mut serde_json::Map<String, Value>)) -> String {
    let mut v: Value = serde_json::from_str(REAL).unwrap();
    edit(v.as_object_mut().unwrap());
    v.to_string()
}

#[test]
fn real_reply_yields_the_shaped_answer_text_usage_and_cost() {
    let r = parse(REAL, true).unwrap();
    assert_eq!(r.structured, Some(json!({"ok": true, "note": "Done."})));
    assert_eq!(r.text.as_deref(), Some(r#"{"ok":true,"note":"Done."}"#));
    assert_eq!(
        r.usage,
        Some(Usage {
            input: 2,
            output: 75,
            cache_read: 0,
            cache_write: 18093
        })
    );
    assert!((r.cost_usd.unwrap() - 0.003_656_3).abs() < 1e-9);
    assert!(r.denials.is_empty());
}

#[test]
fn usage_sums_every_model_over_the_session_usage() {
    let s = real_with(|o| {
        o.insert(
            "modelUsage".into(),
            json!({
                "a": {"inputTokens": 2, "outputTokens": 10, "cacheReadInputTokens": 100, "cacheCreationInputTokens": 50},
                "b": {"inputTokens": 1, "outputTokens": 5}
            }),
        );
    });
    assert_eq!(
        parse(&s, false).unwrap().usage,
        Some(Usage {
            input: 3,
            output: 15,
            cache_read: 100,
            cache_write: 50
        })
    );
    assert_eq!(
        parse(&s, false).unwrap().identity,
        Some(Identity {
            agent: None,
            models: vec!["a".into(), "b".into()],
            source: "claude.modelUsage".into(),
        })
    );
}

#[test]
fn session_usage_when_no_model_is_listed() {
    let s = real_with(|o| {
        o.remove("modelUsage");
    });
    assert_eq!(
        parse(&s, false).unwrap().usage,
        Some(Usage {
            input: 2,
            output: 75,
            cache_read: 0,
            cache_write: 18093
        })
    );
    assert_eq!(parse(&s, false).unwrap().identity, None);
}

#[test]
fn a_failed_turn_is_an_error_with_its_subtype() {
    let s = real_with(|o| {
        o.insert("subtype".into(), json!("error_max_turns"));
    });
    assert!(
        matches!(parse(&s, false), Err(AgentError::Failed { subtype }) if subtype == "error_max_turns")
    );
    let s = real_with(|o| {
        o.insert("is_error".into(), json!(true));
    });
    assert!(matches!(parse(&s, false), Err(AgentError::Failed { .. })));
}

#[test]
fn a_schema_without_an_object_answer_is_an_error_but_text_alone_is_fine() {
    let s = real_with(|o| {
        o.insert("structured_output".into(), json!("x"));
    });
    assert!(matches!(
        parse(&s, true),
        Err(AgentError::NoStructuredOutput)
    ));
    assert_eq!(parse(&s, false).unwrap().structured, None);
}

#[test]
fn unreadable_replies_are_errors() {
    for s in ["not json", "null", "[]", ""] {
        assert!(
            matches!(
                parse(s, false),
                Err(AgentError::Unreadable(_) | AgentError::NotAnObject)
            ),
            "{s}"
        );
    }
}

#[test]
fn denials_read_as_tool_and_squashed_detail_cut_short() {
    let long = "x".repeat(200);
    let s = real_with(|o| {
        o.insert(
            "permission_denials".into(),
            json!([
                {"tool_name": "Bash", "tool_input": {"command": "rtk   git\nstatus"}},
                {"tool_name": "Write", "tool_input": {"file_path": "/x"}},
                {"tool_name": "Bash", "tool_input": {"command": long}},
                {}
            ]),
        );
    });
    let d = parse(&s, false).unwrap().denials;
    assert_eq!(d[0], "Bash(rtk git status)");
    assert_eq!(d[1], "Write(/x)");
    assert_eq!(d[2].len(), "Bash()".len() + DENIAL_DETAIL);
    assert_eq!(d[3], "?()");
}

#[test]
fn a_negative_cost_is_no_cost() {
    let s = real_with(|o| {
        o.insert("total_cost_usd".into(), json!(-1.0));
    });
    assert_eq!(parse(&s, false).unwrap().cost_usd, None);
}

#[test]
fn a_reply_that_says_no_spend_has_unknown_tokens_never_zero() {
    let s = real_with(|o| {
        o.remove("modelUsage");
        o.remove("usage");
    });
    assert_eq!(parse(&s, false).unwrap().usage, None);
}

#[test]
fn models_whose_counts_sum_past_a_count_leave_the_tokens_unknown() {
    let s = real_with(|o| {
        o.insert(
            "modelUsage".into(),
            json!({
                "a": {"inputTokens": u64::MAX, "outputTokens": 1},
                "b": {"inputTokens": 1, "outputTokens": 1}
            }),
        );
    });
    assert_eq!(parse(&s, false).unwrap().usage, None);
}

#[test]
fn a_tally_is_unknown_until_said_and_for_good_once_a_part_is_past_a_count() {
    let one = Usage {
        input: 1,
        ..Usage::default()
    };
    let mut t = Tally::default();
    assert_eq!(t.usage(), None);
    t.add(&one);
    t.add(&one);
    assert_eq!(
        t.usage(),
        Some(Usage {
            input: 2,
            ..Usage::default()
        })
    );
    t.add(&Usage {
        input: u64::MAX,
        ..Usage::default()
    });
    assert_eq!(t.usage(), None);
    t.add(&one);
    assert_eq!(t.usage(), None, "a sum past a count stays unknown");
}

#[test]
fn a_total_past_a_count_is_unknown() {
    let big = Usage {
        input: u64::MAX,
        output: 1,
        ..Usage::default()
    };
    assert_eq!(big.total(), None);
    let small = Usage {
        input: 1,
        output: 2,
        cache_read: 3,
        cache_write: 4,
    };
    assert_eq!(small.total(), Some(10));
}

#[test]
fn only_a_finite_non_negative_price_is_a_price() {
    assert_eq!(price(Some(0.5)), Some(0.5));
    assert_eq!(price(Some(0.0)), Some(0.0));
    for bad in [-0.01, f64::INFINITY, f64::NAN] {
        assert_eq!(price(Some(bad)), None, "{bad}");
    }
    assert_eq!(price(None), None);
}
