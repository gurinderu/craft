//! Antigravity CLI 1.5.32 (realm @nick/craft, nodes #994, #995). One user event on
//! stdin, then EOF. With stream input there is no `-p` argument.

mod page;
mod reply;
mod watch;

pub use page::pi_diagnostics;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::json;

use crate::{AgentBackend, AgentError, AgentReply, AgentRequest, subprocess};

const STDOUT_BYTES: usize = 16 * 1024 * 1024;
const STDERR_BYTES: usize = 1024 * 1024;
const EVENT_BYTES: usize = 2 * 1024 * 1024;

/// Run `<command> models` in `cwd` under process-group isolation with bounded stdout/stderr,
/// returning raw stdout when it exits 0 within `timeout` and `stdout_limit` bytes.
pub async fn models_output(
    command: &Path,
    cwd: &Path,
    timeout: Duration,
    stdout_limit: usize,
) -> Option<String> {
    let args = ["models".to_owned()];
    let spawn = subprocess::Spawn {
        program: command,
        args: &args,
        cwd,
        stdin: b"",
        env: &[],
    };
    let run = subprocess::bounded_output(spawn, stdout_limit, STDERR_BYTES, stdout_limit, |_| None);
    let output = tokio::time::timeout(timeout, run).await.ok()?.ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

/// One fresh headless invocation per task, using the host's login.
#[derive(Clone, Debug)]
pub struct Agy {
    pub command: PathBuf,
    pub timeout: Duration,
    /// The installed rubrics may be outside the repository.
    pub skills: PathBuf,
}

fn read_rule(path: &Path) -> Option<String> {
    if !path.is_absolute() {
        return None;
    }
    let text = path.to_str()?;
    if text.is_empty()
        || text
            .chars()
            .any(|c| c.is_control() || matches!(c, '(' | ')' | '*'))
    {
        return None;
    }
    Some(format!("read_file({text})"))
}

fn settings(extra_read_files: &[PathBuf]) -> String {
    let mut allow = vec!["command(*)".to_owned()];
    let mut push_unique = |rule: String| {
        if !allow.contains(&rule) {
            allow.push(rule);
        }
    };
    for path in extra_read_files {
        let Some(rule) = read_rule(path) else {
            continue;
        };
        push_unique(rule);
        if let Ok(canonical) = std::fs::canonicalize(path)
            && canonical != *path
            && let Some(canon_rule) = read_rule(&canonical)
        {
            push_unique(canon_rule);
        }
    }
    json!({
        "agentMode": "",
        "toolPermission": "request-review",
        "allowNonWorkspaceAccess": false,
        "permissions": {
            "allow": allow,
            "deny": [
                "download_url(*)",
                "execute_url(*)",
                "mcp(*)",
                "read_url(*)",
                "unsandboxed(*)",
                "write_file(*)"
            ]
        }
    })
    .to_string()
}

impl AgentBackend for Agy {
    async fn run(&self, request: &AgentRequest) -> Result<AgentReply, AgentError> {
        let extra_read_files = if request.schema.is_some() {
            request.extra_read_files.as_slice()
        } else {
            &[]
        };
        let mut args = vec![
            "--input-format".into(),
            "stream-json".into(),
            "--output-format".into(),
            "stream-json".into(),
            "--disable-slash-commands".into(),
            "--sandbox".into(),
            "--settings".into(),
            settings(extra_read_files),
        ];
        if let Some(model) = &request.model {
            args.extend(["--model".into(), model.clone()]);
        }
        // Keep the private file alive through wait, also removing it on cancellation.
        let _schema = if let Some(schema) = &request.schema {
            let mut file = tempfile::Builder::new().suffix(".json").tempfile()?;
            file.write_all(schema.to_string().as_bytes())?;
            let path = file.into_temp_path();
            args.extend(["--json-schema".into(), path.display().to_string()]);
            if request.needs_skills {
                args.extend(["--add-dir".into(), self.skills.display().to_string()]);
            }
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
        let mut watch = watch::LoginWatch::default();
        let run =
            subprocess::bounded_output(spawn, STDOUT_BYTES, STDERR_BYTES, EVENT_BYTES, |chunk| {
                watch.push(chunk)
            });
        let output = tokio::time::timeout(self.timeout, run)
            .await
            .map_err(|_elapsed| AgentError::TimedOut(self.timeout))??;
        reply::read(&output, request.schema.is_some())
    }
}
