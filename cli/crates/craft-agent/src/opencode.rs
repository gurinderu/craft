//! The `opencode` backend: each run is one `opencode run --format json` subprocess in the request's
//! directory — the reviewed repository, as opencode has no directory flag — on the request's agent,
//! its prompt on stdin (realm @nick/craft, nodes #499, #502). opencode has no read-only switch: a
//! task is read-only by its agent's own permissions, which the caller chooses. The reply is the
//! text of the last step ([`stream::read`]); its answer is the last ```` ```craft-answer ```` block
//! in it, read as pi's is ([`crate::pi::answer::answer_of`]). A run with no answer whose tool uses
//! the agent's permissions refused is [`AgentError::Denied`], with whether any other went through,
//! for its caller to judge. The login and the default model are opencode's own. Each run's session,
//! with the child sessions its agents made under it, is deleted once the answer is read: the run's
//! record keeps the prompt, the answer and the spend, which is what a later reading needs.

mod denial;
pub mod server;
pub mod stream;

pub use server::{Server, ServerError};

use std::path::{Path, PathBuf};
use std::process::Output;
use std::time::Duration;

use serde_json::Value;

use crate::pi::answer::answer_of;
use crate::{AgentBackend, AgentError, AgentReply, AgentRequest, Spent, subprocess};

/// Runs agents through `opencode run`.
#[derive(Clone)]
pub struct OpenCode {
    /// The CLI to run, `opencode` by default.
    pub command: PathBuf,
    /// A run that takes longer is killed.
    pub timeout: Duration,
    /// Variables set for every run on top of craft's own environment.
    pub env: Vec<(String, String)>,
    /// Whether each run's session is deleted once its answer is read (`session delete`, 2.x): a
    /// task's session is a by-product of the run, and craft's own record keeps what it needs —
    /// the prompt, the answer, the spend — so nothing is lost with it (realm @nick/craft).
    pub delete_session: bool,
    /// Dedicated OpenCode 2.x server URL (`--server <url>`), passed to every OpenCode command
    /// (`run`, `debug`, `session delete`) so craft never attaches to or autostarts the user's
    /// background service (realm @nick/craft, nodes #985, #990, #1020, #1049).
    pub server: Option<String>,
}

impl std::fmt::Debug for OpenCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OpenCode")
            .field("command", &self.command)
            .field("timeout", &self.timeout)
            .field("env", &server::redacted_env(&self.env))
            .field("delete_session", &self.delete_session)
            .field("server", &self.server)
            .finish()
    }
}

impl Default for OpenCode {
    fn default() -> Self {
        Self {
            command: PathBuf::from("opencode"),
            timeout: Duration::from_hours(2),
            env: Vec::new(),
            delete_session: true,
            server: None,
        }
    }
}

impl OpenCode {
    /// The argv for one run; the prompt goes on stdin.
    #[must_use]
    pub fn argv(request: &AgentRequest) -> Vec<String> {
        let mut argv: Vec<String> = ["run", "--format", "json"].map(String::from).into();
        if let Some(agent) = &request.agent {
            argv.push("--agent".into());
            argv.push(agent.clone());
        }
        if let Some(model) = &request.model {
            argv.push("--model".into());
            argv.push(model.clone());
        }
        argv
    }

    fn append_server(&self, args: &mut Vec<String>) {
        if let Some(url) = &self.server {
            args.push("--server".into());
            args.push(url.clone());
        }
    }

    fn run_argv(&self, request: &AgentRequest) -> Vec<String> {
        let mut argv = Self::argv(request);
        self.append_server(&mut argv);
        argv
    }

    /// Runs one of OpenCode's own commands (`debug config`, `debug agents`, `agent list`) as each
    /// run's `opencode run` is spawned — the same CLI, environment, `--server` URL and directory
    /// `cwd`, in a process group of its own stopped when the future is dropped.
    ///
    /// # Errors
    /// Returns [`AgentError`] when the CLI cannot spawn, fails I/O, or exceeds `limit`.
    pub async fn said_output(
        &self,
        args: &[&str],
        cwd: &Path,
        limit: Duration,
    ) -> Result<Output, AgentError> {
        let mut command_args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
        self.append_server(&mut command_args);
        let spawn = subprocess::Spawn {
            program: &self.command,
            args: &command_args,
            cwd,
            env: &self.env,
            stdin: b"",
        };
        match tokio::time::timeout(limit, subprocess::output(spawn)).await {
            Ok(out) => out,
            Err(_elapsed) => Err(AgentError::TimedOut(limit)),
        }
    }

    /// What this OpenCode printed for `args`, one of its own commands (`debug config`), spawned as
    /// each run's `opencode run` is — the same CLI, environment, `--server` URL and directory
    /// `cwd`, through the same subprocess, in a process group of its own stopped when the future is
    /// dropped — so it reaches the server a run reaches; `None` when it failed or outlived `limit`.
    pub async fn said(&self, args: &[&str], cwd: &Path, limit: Duration) -> Option<String> {
        let out = self.said_output(args, cwd, limit).await.ok()?;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
    }

    /// Deletes the run's session, and its child sessions with it: opencode's `session delete`
    /// takes a session's children along. Best effort — a session already gone or a host without
    /// the command leaves nothing to report, and the answer is read already either way. It runs in
    /// the run's own directory, targeting the same server and carrying the same environment.
    async fn delete(&self, id: &str, cwd: &Path) {
        let mut args = vec!["session".to_owned(), "delete".to_owned(), id.to_owned()];
        self.append_server(&mut args);
        let spawn = subprocess::Spawn {
            program: &self.command,
            args: &args,
            cwd,
            env: &self.env,
            stdin: b"",
        };
        let _deleted =
            tokio::time::timeout(Duration::from_secs(30), subprocess::output(spawn)).await;
    }
}

/// What a failed run said: its error events' messages when it printed any, else stdout as it is.
fn said(errors: &[String], stdout: &[u8]) -> String {
    if errors.is_empty() {
        String::from_utf8_lossy(stdout).trim().to_owned()
    } else {
        errors.join("\n")
    }
}

impl AgentBackend for OpenCode {
    async fn run(&self, request: &AgentRequest) -> Result<AgentReply, AgentError> {
        self.run_read(request).await.0
    }
}

impl OpenCode {
    /// [`AgentBackend::run`], with what each error event the run printed marked apart from its
    /// words ([`stream::Marks`]), for a caller that judges a refusal by them (realm @nick/craft,
    /// node #923); none when the run printed no event to read.
    pub async fn run_read(
        &self,
        request: &AgentRequest,
    ) -> (Result<AgentReply, AgentError>, Vec<stream::Marks>) {
        let mut marks = Vec::new();
        let ran = self.read_run(request, &mut marks).await;
        (ran, marks)
    }

    async fn read_run(
        &self,
        request: &AgentRequest,
        marks: &mut Vec<stream::Marks>,
    ) -> Result<AgentReply, AgentError> {
        let argv = self.run_argv(request);
        let spawn = subprocess::Spawn {
            program: &self.command,
            args: &argv,
            cwd: &request.cwd,
            env: &self.env,
            stdin: request.prompt.as_bytes(),
        };
        let output = match tokio::time::timeout(self.timeout, subprocess::output(spawn)).await {
            Ok(output) => output?,
            // A run stopped on its timeout printed no event for craft to read, so the session it
            // made cannot be named: it stays, with the child sessions under it, until a sweep.
            Err(_elapsed) => return Err(AgentError::TimedOut(self.timeout)),
        };
        let read = stream::read(&String::from_utf8_lossy(&output.stdout));
        marks.clone_from(&read.marks);
        // The session is a by-product of the run: its answer, its spend and its refusals are read
        // already, and craft's record of the task keeps those, so the session goes with its child
        // sessions — whatever the run came back with.
        if self.delete_session
            && let Some(id) = &read.session_id
        {
            self.delete(id, &request.cwd).await;
        }
        let answer = answer_of(&read.text);
        // What its steps spent, kept whether or not they answered.
        let spent = Spent {
            usage: read.usage,
            cost_usd: read.cost_usd,
        };
        // An error event with no answer is a failure even on a clean exit: its words may say the
        // login or the usage limit.
        if !output.status.success() || (answer.is_none() && !read.errors.is_empty()) {
            return Err(AgentError::Quit {
                code: output.status.code(),
                stderr: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
                stdout: said(&read.errors, &output.stdout),
                errors: read.errors.clone(),
                marks: read.marks,
                spent: Box::new(spent),
            });
        }
        let Some(answer) = answer else {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
            let stdout = read.text.trim().to_owned();
            return Err(if read.denials.is_empty() {
                AgentError::NoAnswer {
                    stderr,
                    stdout,
                    spent,
                }
            } else {
                AgentError::Denied {
                    denials: read.denials,
                    looked: read.looked > 0,
                    cwd: request.cwd.clone(),
                    stderr,
                    stdout,
                    spent: Box::new(spent),
                }
            });
        };
        Ok(AgentReply {
            structured: Some(Value::Object(answer)),
            text: Some(read.text),
            usage: read.usage,
            cost_usd: read.cost_usd,
            denials: read.denials.iter().map(stream::Denial::described).collect(),
            identity: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn argv_names_the_agent_and_model_only_when_set() {
        let request = AgentRequest {
            label: "t".into(),
            agent: Some("review-task".into()),
            prompt: "--do this".into(),
            model: Some("anthropic/claude-x#high".into()),
            thinking: None,
            schema: None,
            allowed_tools: Vec::new(),
            cwd: PathBuf::from("/repo"),
            needs_skills: true,
            extra_read_files: Vec::new(),
            extra_read_dirs: Vec::new(),
        };
        assert_eq!(
            OpenCode::argv(&request),
            [
                "run",
                "--format",
                "json",
                "--agent",
                "review-task",
                "--model",
                "anthropic/claude-x#high"
            ]
        );
        let bare = AgentRequest {
            agent: None,
            model: None,
            ..request
        };
        assert_eq!(OpenCode::argv(&bare), ["run", "--format", "json"]);
    }
}
