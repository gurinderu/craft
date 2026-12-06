//! pi's JSON assistant messages, selected by `--mode json` (realm @nick/craft, nodes #825, #830).
use serde_json::Value;

use crate::reply::Identity;

pub(super) fn read(stdout: &str) -> (String, Option<Identity>) {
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
    (text.unwrap_or_else(|| stdout.to_owned()), identity)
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
        .map(|m| message_text(&m).trim().to_owned())
        .unwrap_or_default()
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

    #[test]
    fn only_assistant_output_proves_identity_and_all_reported_models_are_kept() {
        let (text, identity) = read(
            r#"{"type":"message_end","message":{"role":"user","provider":"requested","model":"wrong"}}
{"type":"message_start","message":{"role":"assistant","provider":"partial","model":"wrong"}}
{"type":"message_end","message":{"role":"assistant","provider":"p","model":"one","content":[{"type":"text","text":"looking"}]}}
{"type":"message_end","message":{"role":"assistant","provider":"p","model":"one","content":[]}}
{"type":"message_end","message":{"role":"assistant","provider":"q","model":"two","content":[{"type":"thinking","thinking":"private"},{"type":"text","text":"final"}]}}"#,
        );
        assert_eq!(text, "final");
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
        assert_eq!(read("plain answer"), ("plain answer".into(), None));
        assert_eq!(
            read(
                r#"{"type":"message_end","message":{"role":"assistant","content":[{"type":"text","text":"final"}]}}"#
            ),
            ("final".into(), None)
        );
        assert_eq!(
            model_of(&serde_json::json!({"model":"m"})),
            Some("m".into())
        );
        assert_eq!(model_of(&serde_json::json!({"model":" "})), None);
    }
}
