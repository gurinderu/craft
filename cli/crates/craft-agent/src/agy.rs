//! Antigravity CLI 1.5.32 (realm @nick/craft, nodes #994, #995). One user event on
//! stdin, then EOF. With stream input there is no `-p` argument.

mod page;
mod reply;

pub use page::pi_diagnostics;

use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;

use serde_json::json;

use crate::{AgentBackend, AgentError, AgentReply, AgentRequest, subprocess};

const STDOUT_BYTES: usize = 16 * 1024 * 1024;
const STDERR_BYTES: usize = 1024 * 1024;
const EVENT_BYTES: usize = 2 * 1024 * 1024;

/// One fresh headless invocation per task, using the host's login.
#[derive(Clone, Debug)]
pub struct Agy {
    pub command: PathBuf,
    pub timeout: Duration,
    /// The installed rubrics may be outside the repository.
    pub skills: PathBuf,
}

fn settings() -> String {
    json!({
        "agentMode": "",
        "toolPermission": "request-review",
        "allowNonWorkspaceAccess": false,
        "permissions": {
            "allow": [
                "command(git diff)",
                "command(git show)",
                "command(git status)",
                "command(git log)",
                "command(git rev-parse)",
                "command(git merge-base)",
                "command(regex:git -C .+ (diff|show|status|log|rev-parse|merge-base))"
            ],
            "deny": [
                "write_file(*)", "mcp(*)", "read_url(*)", "execute_url(*)",
                "download_url(*)", "unsandboxed(*)"
            ]
        }
    })
    .to_string()
}

impl AgentBackend for Agy {
    async fn run(&self, request: &AgentRequest) -> Result<AgentReply, AgentError> {
        let mut args = vec![
            "--input-format".into(),
            "stream-json".into(),
            "--output-format".into(),
            "stream-json".into(),
            "--disable-slash-commands".into(),
            "--sandbox".into(),
            "--settings".into(),
            settings(),
        ];
        if let Some(model) = &request.model {
            args.extend(["--model".into(), model.clone()]);
        }
        // Keep the private file alive through wait, also removing it on cancellation.
        let _schema = if let Some(schema) = &request.schema {
            let mut file = tempfile::Builder::new().suffix(".json").tempfile()?;
            file.write_all(schema.to_string().as_bytes())?;
            let path = file.into_temp_path();
            args.extend([
                "--json-schema".into(),
                path.display().to_string(),
                "--add-dir".into(),
                self.skills.display().to_string(),
            ]);
            Some(path)
        } else {
            None
        };
        let event = json!({"event":"user","message":{"content":request.prompt}});
        let input = format!("{event}\n");
        let spawn = subprocess::Spawn {
            program: &self.command,
            args: &args,
            cwd: &request.cwd,
            stdin: input.as_bytes(),
            env: &[],
        };
        let run = subprocess::bounded_output(
            spawn,
            STDOUT_BYTES,
            STDERR_BYTES,
            EVENT_BYTES,
            reply::login_prompt,
        );
        let output = tokio::time::timeout(self.timeout, run)
            .await
            .map_err(|_elapsed| AgentError::TimedOut(self.timeout))??;
        reply::read(&output, request.schema.is_some())
    }
}
