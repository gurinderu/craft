use std::path::Path;
use std::time::Duration;

use craft_agent::AgentRequest;
use craft_agent::agy::Agy;
use serde_json::json;

use super::common;

#[expect(clippy::unwrap_used, reason = "a missing test host fails the test")]
pub(super) fn host(dir: &Path, script: &str) -> Agy {
    let command = dir.join("agy");
    common::write_executable(&command, &format!("#!/bin/sh\n{script}\n")).unwrap();
    Agy {
        command,
        timeout: Duration::from_secs(10),
        skills: dir.join("installed skills"),
    }
}

pub(super) fn request(dir: &Path) -> AgentRequest {
    AgentRequest {
        label: "lens".into(),
        agent: None,
        prompt: "/review\none turn".into(),
        model: Some("gemini-test".into()),
        thinking: None,
        schema: Some(json!({"type":"object","properties":{"a":{"type":"string"}}})),
        allowed_tools: Vec::new(),
        cwd: dir.to_owned(),
    }
}

pub(super) const GOOD: &str = r#"{"event":"result","result":{"status":"SUCCESS","structured_output":{"a":"ok"},"usage":{"input_tokens":10415,"output_tokens":657,"cache_read_tokens":8113,"thinking_tokens":616,"total_tokens":11072}}}"#;
