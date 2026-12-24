//! pi's JSON assistant messages, selected by `--mode json` (realm @nick/craft, nodes #825, #830).
//! Each assistant `message_end` carries what that one request spent in `message.usage` —
//! `input`, `output`, `cacheRead`, `cacheWrite` and its price in `cost.total` (pi 1.7.0, observed;
//! realm @nick/craft, node #904); `turn_end` and `agent_end` repeat those messages and are not
//! counted again.
use serde_json::Value;

use crate::opencode::stream::count;
use crate::reply::Identity;
use crate::{Tally, Usage};

/// What [`failure`] says of an error pi gave no message for.
pub(super) const UNEXPLAINED: &str = "pi stopped: error";

/// The final assistant message's text, `None` when no such message ended.
pub(super) fn read(stdout: &str) -> (Option<String>, Option<Identity>) {
    let mut text = None;
    let mut models = Vec::new();
    for event in stdout
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
    {
        if event.get("type").and_then(Value::as_str) != Some("message_end") {
            continue;
        }
        let Some(message) = event.get("message").filter(|m| m["role"] == "assistant") else {
            continue;
        };
        text = Some(message_text(message));
        if let Some(model) = model_of(message)
            && !models.contains(&model)
        {
            models.push(model);
        }
    }
    let identity = (!models.is_empty()).then(|| Identity {
        agent: None,
        models,
        source: "pi.message_end".into(),
    });
    (text, identity)
}

/// The output without pi's own events, which are never the answer (realm @nick/craft, nodes
/// #1012, #1034).
pub(super) fn without_events(stdout: &str) -> String {
    stdout.split_inclusive('\n').filter(|l| !event(l)).collect()
}

/// Whether a line is one of pi's events, by the names pi 1.10.0 gives them: an object with another
/// `type` may be a line of a bare answer.
fn event(line: &str) -> bool {
    const FAMILIES: [&str; 11] = [
        "agent_",
        "auto_retry_",
        "compaction_",
        "entry_",
        "message_",
        "queue_",
        "session",
        "summarization_",
        "thinking_level_",
        "tool_execution_",
        "turn_",
    ];
    serde_json::from_str::<Value>(line).is_ok_and(|v| {
        v.get("type")
            .and_then(Value::as_str)
            .is_some_and(|t| FAMILIES.iter().any(|f| t.starts_with(f)))
    })
}

/// Every assistant message's spend summed, and its price; each `None` when no message said one,
/// and the tokens when a part's sum is past what a count holds. A failed message that says nothing
/// was spent — every count and its price zero, the placeholder pi puts in place of a provider's
/// reading — says no spend: unknown, never zero (realm @nick/craft, node #892).
pub(super) fn spend(stdout: &str) -> (Option<Usage>, Option<f64>) {
    let mut usage = Tally::default();
    let mut cost = None;
    for event in stdout
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter(|e| e.get("type").and_then(Value::as_str) == Some("message_end"))
    {
        let Some(message) = event.get("message").filter(|m| m["role"] == "assistant") else {
            continue;
        };
        let Some(u) = message.get("usage").filter(|u| u.is_object()) else {
            continue;
        };
        let price = u.pointer("/cost/total").and_then(Value::as_f64);
        let said = message_usage(u);
        if said.is_some_and(|s| placeholder(message, &s, price)) {
            continue;
        }
        match said {
            Some(s) => usage.add(&s),
            // A count that is no whole number of tokens: the sum is unknown for good, its price
            // still a price.
            None => usage = Tally::Past,
        }
        if let Some(c) = crate::price(price) {
            *cost.get_or_insert(0.0) += c;
        }
    }
    (usage.usage(), cost.filter(|c: &f64| c.is_finite()))
}

/// A message's tokens; `None` when a count is no whole number of tokens.
fn message_usage(u: &Value) -> Option<Usage> {
    Some(Usage {
        input: count(u, "input")?,
        output: count(u, "output")?,
        cache_read: count(u, "cacheRead")?,
        cache_write: count(u, "cacheWrite")?,
    })
}

/// Whether a failed message's spend is pi's placeholder: nothing counted and no price.
fn placeholder(message: &Value, said: &Usage, price: Option<f64>) -> bool {
    let failed = matches!(
        message.get("stopReason").and_then(Value::as_str),
        Some("error" | "aborted")
    );
    failed && *said == Usage::default() && price.is_none_or(|c| c <= 0.0)
}

/// Why the final assistant message failed, when it did: in JSON mode pi exits 0 on a response
/// that ended in an error, an abort or the length limit, and says so only in that message.
pub(super) fn failure(stdout: &str) -> Option<String> {
    let last = stdout
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter(|e| e.get("type").and_then(Value::as_str) == Some("message_end"))
        .filter_map(|e| e.get("message").cloned())
        .rfind(|m| m["role"] == "assistant")?;
    let reason = last.get("stopReason").and_then(Value::as_str)?;
    if !matches!(reason, "error" | "aborted" | "length") {
        return None;
    }
    let said = last
        .get("errorMessage")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    Some(said.map_or_else(|| format!("pi stopped: {reason}"), str::to_owned))
}

/// What pi itself said on a failure: its error, else its final assistant text; the raw output only
/// when it printed no JSON event. Never the stream, whose tool results quote whatever files say.
pub(super) fn words(stdout: &str) -> String {
    if let Some(said) = failure(stdout) {
        return said;
    }
    if !has_events(stdout) {
        return stdout.trim().to_owned();
    }
    stdout
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter(|e| e.get("type").and_then(Value::as_str) == Some("message_end"))
        .filter_map(|e| e.get("message").cloned())
        .rfind(|m| m["role"] == "assistant")
        .map_or_default(|m| message_text(&m).trim().to_owned())
}

/// Whether pi printed a JSON event.
fn has_events(stdout: &str) -> bool {
    stdout
        .lines()
        .any(|l| serde_json::from_str::<Value>(l).is_ok_and(|v| v.is_object()))
}

/// What pi printed when it printed no JSON event: no turn ran, so the words are pi's own (realm
/// @nick/craft, node #889); `None` when it printed an event, or nothing.
pub(super) fn bare(stdout: &str) -> Option<String> {
    let said = stdout.trim();
    (!has_events(stdout) && !said.is_empty()).then(|| said.to_owned())
}

fn message_text(message: &Value) -> String {
    message
        .get("content")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|part| part["type"] == "text")
        .filter_map(|part| part.get("text").and_then(Value::as_str))
        .collect::<Vec<_>>()
        .join("\n")
}

fn model_of(message: &Value) -> Option<String> {
    let model = message.get("model")?.as_str()?.trim();
    if model.is_empty() {
        return None;
    }
    let provider = message
        .get("provider")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    Some(if provider.is_empty() {
        model.into()
    } else {
        format!("{provider}/{model}")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A real `pi -p --mode json` of pi 1.7.0: three requests, two tool uses between them.
    const REAL: &str = include_str!("../../tests/fixtures/pi-1.7.0-json-tools.jsonl");

    #[test]
    fn every_assistant_request_is_summed_once_and_no_usage_is_unknown() {
        let (usage, cost) = spend(REAL);
        assert_eq!(
            usage,
            Some(Usage {
                input: 2429,
                output: 60,
                cache_read: 0,
                cache_write: 0
            })
        );
        // The fixture's three prices, 8.86e-5, 9.67e-5 and 8.76e-5, each summed once.
        let cost = cost.unwrap();
        assert!((cost - 0.000_272_9).abs() < 1e-12, "{cost}");
        assert_eq!(spend("plain answer"), (None, None));
        // A message whose turn never ended is counted all the same; only `message_end` is read.
        let lone = r#"{"type":"message_end","message":{"role":"assistant","usage":{"input":4,"output":1}}}"#;
        assert_eq!(spend(lone).0.and_then(|u| u.total()), Some(5));
        assert_eq!(
            spend(lone).1,
            None,
            "tokens with no price say no price, never 0"
        );
        let priced = r#"{"type":"message_end","message":{"role":"assistant","usage":{"input":2,"output":1,"cost":{"total":0.25}}}}"#;
        assert_eq!(
            spend(&format!("{lone}\n{priced}")),
            (
                Some(Usage {
                    input: 6,
                    output: 2,
                    cache_read: 0,
                    cache_write: 0
                }),
                Some(0.25)
            ),
            "a message with no price adds nothing to the price the others said"
        );
        let echo =
            r#"{"type":"turn_end","message":{"role":"assistant","usage":{"input":4,"output":1}}}"#;
        assert_eq!(spend(echo), (None, None), "a turn's echo is not a request");
        assert_eq!(
            spend(
                r#"{"type":"message_end","message":{"role":"assistant","content":[{"type":"text","text":"final"}]}}"#
            ),
            (None, None)
        );
    }

    #[test]
    fn a_failed_message_that_counted_nothing_says_no_spend() {
        let placeholder = r#"{"type":"message_end","message":{"role":"assistant","stopReason":"error","errorMessage":"boom","usage":{"input":0,"output":0,"cacheRead":0,"cacheWrite":0,"totalTokens":0,"cost":{"input":0,"output":0,"total":0}}}}"#;
        assert_eq!(spend(placeholder), (None, None));
        let spent = r#"{"type":"message_end","message":{"role":"assistant","usage":{"input":4,"output":1,"cost":{"total":0.5}}}}"#;
        let (usage, cost) = spend(&format!("{spent}\n{placeholder}"));
        assert_eq!(usage.and_then(|u| u.total()), Some(5));
        assert_eq!(cost, Some(0.5));
        let failed_but_counted = r#"{"type":"message_end","message":{"role":"assistant","stopReason":"error","usage":{"input":3,"output":0}}}"#;
        assert_eq!(spend(failed_but_counted).0.and_then(|u| u.total()), Some(3));
        let zero_answered = r#"{"type":"message_end","message":{"role":"assistant","stopReason":"stop","usage":{"input":0,"output":0}}}"#;
        assert_eq!(
            spend(zero_answered).0,
            Some(Usage::default()),
            "a zero a message that ended well said is kept"
        );
    }

    #[test]
    fn a_count_that_is_no_whole_number_of_tokens_leaves_the_tokens_unknown() {
        for bad in [
            r#""input":-1"#,
            r#""output":1.5"#,
            r#""cacheRead":"3""#,
            r#""cacheWrite":null"#,
        ] {
            let out = format!(
                r#"{{"type":"message_end","message":{{"role":"assistant","usage":{{{bad},"cost":{{"total":0.5}}}}}}}}
{{"type":"message_end","message":{{"role":"assistant","usage":{{"input":1}}}}}}"#
            );
            assert_eq!(spend(&out), (None, Some(0.5)), "{bad}: the price stands");
        }
    }

    #[test]
    fn a_bad_price_is_no_price_and_counts_past_a_count_are_unknown() {
        let negative = r#"{"type":"message_end","message":{"role":"assistant","usage":{"input":1,"cost":{"total":-2.0}}}}"#;
        assert_eq!(spend(negative).1, None);
        let max = u64::MAX;
        let past = format!(
            r#"{{"type":"message_end","message":{{"role":"assistant","usage":{{"input":{max}}}}}}}
{{"type":"message_end","message":{{"role":"assistant","usage":{{"input":1}}}}}}"#
        );
        assert_eq!(spend(&past).0, None);
    }

    #[test]
    fn only_assistant_output_proves_identity_and_all_reported_models_are_kept() {
        let (text, identity) = read(
            r#"{"type":"message_end","message":{"role":"user","provider":"requested","model":"wrong"}}
{"type":"message_start","message":{"role":"assistant","provider":"partial","model":"wrong"}}
{"type":"message_end","message":{"role":"assistant","provider":"p","model":"one","content":[{"type":"text","text":"looking"}]}}
{"type":"message_end","message":{"role":"assistant","provider":"p","model":"one","content":[]}}
{"type":"message_end","message":{"role":"assistant","provider":"q","model":"two","content":[{"type":"thinking","thinking":"private"},{"type":"text","text":"final"}]}}"#,
        );
        assert_eq!(text.as_deref(), Some("final"));
        assert_eq!(
            identity,
            Some(Identity {
                agent: None,
                models: vec!["p/one".into(), "q/two".into()],
                source: "pi.message_end".into()
            })
        );
    }

    #[test]
    fn absent_metadata_stays_unknown_and_plain_legacy_output_still_reads() {
        assert_eq!(read("plain answer"), (None, None));
        assert_eq!(without_events("plain answer"), "plain answer");
        assert_eq!(
            read(
                r#"{"type":"message_end","message":{"role":"assistant","content":[{"type":"text","text":"final"}]}}"#
            ),
            (Some("final".into()), None)
        );
        assert_eq!(
            model_of(&serde_json::json!({"model":"m"})),
            Some("m".into())
        );
        assert_eq!(model_of(&serde_json::json!({"model":" "})), None);
    }

    #[test]
    fn pis_own_events_are_not_the_text_and_another_type_is() {
        let out = "{\"type\":\"agent_start\"}\r\nleft\r\n{\"a\":1}\n{\"type\":1}\n{\"type\":\"bug\"}\n{\"type\":\"turn_start\"}";
        assert_eq!(
            without_events(out),
            "left\r\n{\"a\":1}\n{\"type\":1}\n{\"type\":\"bug\"}\n"
        );
        let real = REAL.lines().filter(|l| !event(l)).count();
        assert_eq!(real, 0, "every line a real pi prints is an event");
    }

    /// The top-level names in pi 1.10.0's `docs/json.md`, its RPC-only ones left out.
    #[test]
    fn every_event_pi_documents_is_dropped() {
        for name in [
            "session",
            "agent_start",
            "agent_end",
            "agent_settled",
            "turn_start",
            "turn_end",
            "message_start",
            "message_update",
            "message_end",
            "tool_execution_start",
            "tool_execution_update",
            "tool_execution_end",
            "queue_update",
            "entry_appended",
            "session_info_changed",
            "thinking_level_changed",
            "compaction_start",
            "compaction_end",
            "auto_retry_start",
            "auto_retry_end",
            "summarization_retry_scheduled",
            "summarization_retry_attempt_start",
            "summarization_retry_finished",
        ] {
            let line = serde_json::json!({"type": name}).to_string();
            assert_eq!(without_events(&line), "", "{name}");
        }
    }
}
