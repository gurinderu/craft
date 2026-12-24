//! The `pi` backend: each run is one `pi -p` subprocess in the request's directory, with no session
//! saved, no context files, skills, prompt templates, extensions or MCP servers, and none of the
//! reviewed branch's own pi resources (`--no-approve`) (realm @nick/craft, nodes #495, #499). pi
//! has no sandbox, so the agent gets no tool that writes or edits a file: it prints its answer,
//! which is read from stdout ([`answer::answer_of`]). pi has no schema output; the request's prompt
//! names the schema itself. The login and the default model are the pi session's own.

pub mod answer;
mod stream;

use std::path::PathBuf;
use std::time::Duration;

use serde_json::Value;

use crate::{AgentBackend, AgentError, AgentReply, AgentRequest, Spent, agy, proxy, subprocess};

/// The tools a task needs: reading the change and its files, git through bash. No write or edit
/// tool. Bash is not contained: pi has no sandbox.
const TOOLS: &str = "read,bash,grep,find,ls";

/// Byte ceiling for passing a prompt on `pi`'s CLI `argv`.
///
/// Larger prompts travel on piped stdin, staying well clear of Linux's 128 KiB `MAX_ARG_STRLEN`
/// (`E2BIG`) ceiling when rubrics are inlined (realm `@nick/craft`, node #1046).
pub const ARGV_PROMPT_LIMIT: usize = 32 * 1024;

/// The reason when a proxy's page is all there is, as [`agy::pi_diagnostics`] words it.
const PAGE: &str = "a proxy returned a page";

/// `text` with any proxy's page cut, the comments that open it too, before it is copied into an error (realm @nick/craft, node
/// #1012).
fn cut(text: &str) -> String {
    agy::pi_diagnostics(&proxy::uncommented(text))
        .trim()
        .to_owned()
}

/// Runs agents through `pi -p`.
#[derive(Debug, Clone)]
pub struct Pi {
    /// The CLI to run, `pi` by default.
    pub command: PathBuf,
    /// A run that takes longer is killed.
    pub timeout: Duration,
    /// Variables set for every run on top of craft's own environment.
    pub env: Vec<(String, String)>,
}

impl Default for Pi {
    fn default() -> Self {
        Self {
            command: PathBuf::from("pi"),
            timeout: Duration::from_hours(2),
            env: Vec::new(),
        }
    }
}

impl Pi {
    /// The argv and stdin bytes for one run: prompts up to [`ARGV_PROMPT_LIMIT`] ride as the last
    /// argv word after `--`; larger prompts travel on piped stdin (`pi -p --mode json` reads
    /// piped stdin as the initial prompt) so argv never approaches `MAX_ARG_STRLEN` (`E2BIG`).
    #[must_use]
    pub fn invocation(request: &AgentRequest) -> (Vec<String>, &[u8]) {
        let mut argv: Vec<String> = [
            "-p",
            "--mode",
            "json",
            "--no-session",
            "--no-context-files",
            "--no-skills",
            "--no-prompt-templates",
            "--no-approve",
            "--no-extensions",
            "--no-mcp",
            "--tools",
            TOOLS,
        ]
        .map(String::from)
        .into();
        if let Some(model) = &request.model {
            argv.push("--model".into());
            argv.push(model.clone());
        }
        // pi's `--thinking <level>` (realm `@nick/craft`, node #519).
        if let Some(level) = &request.thinking {
            argv.push("--thinking".into());
            argv.push(level.clone());
        }
        if request.prompt.len() <= ARGV_PROMPT_LIMIT {
            argv.push("--".into());
            argv.push(request.prompt.clone());
            (argv, &[])
        } else {
            (argv, request.prompt.as_bytes())
        }
    }

    /// The argv for one run; prompts up to [`ARGV_PROMPT_LIMIT`] sit at the end after `--`.
    #[must_use]
    pub fn argv(request: &AgentRequest) -> Vec<String> {
        Self::invocation(request).0
    }
}

impl AgentBackend for Pi {
    async fn run(&self, request: &AgentRequest) -> Result<AgentReply, AgentError> {
        let (argv, stdin) = Self::invocation(request);
        let spawn = subprocess::Spawn {
            program: &self.command,
            args: &argv,
            cwd: &request.cwd,
            env: &self.env,
            stdin,
        };
        let output = tokio::time::timeout(self.timeout, subprocess::output(spawn))
            .await
            .map_err(|_elapsed| AgentError::TimedOut(self.timeout))??;
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = cut(&String::from_utf8_lossy(&output.stderr));
        let quit = |said: &str, own: Option<String>, spent| AgentError::Quit {
            code: output.status.code(),
            stderr: stderr.clone(),
            stdout: cut(said),
            // An error that says nothing hides no diagnostic on stderr (node #1019).
            errors: own
                .map(|own| cut(&own))
                .filter(|own| stderr.is_empty() || (own != stream::UNEXPLAINED && own != PAGE))
                .into_iter()
                .collect(),
            marks: Vec::new(),
            spent: Box::new(spent),
        };
        // A script can itself contain lines shaped like pi's events.
        let outside = proxy::reply(&stdout);
        let stdout = outside.as_deref().unwrap_or(&stdout);
        // pi's own words only: the limit check reads them, and the stream quotes files. Its
        // error is its failed final message, or on a failed exit what it printed with no event;
        // never the agent's final text, which `words` falls back to (realm @nick/craft, node #889).
        let failure = stream::failure(stdout);
        // What its assistant messages spent, kept whether or not they answered.
        let (usage, cost_usd) = stream::spend(stdout);
        let spent = Spent { usage, cost_usd };
        if !output.status.success() {
            let own = failure.or_else(|| stream::bare(stdout));
            let said = stream::words(stdout);
            let page_alone = outside.is_some() && said.is_empty();
            return Err(quit(if page_alone { PAGE } else { &said }, own, spent));
        }
        // In JSON mode pi exits 0 on a failed response; it stops the run as a failed exit would.
        if let Some(said) = failure {
            return Err(quit(&said, Some(said.clone()), spent));
        }
        let (reply, identity) = stream::read(stdout);
        let replied = reply.is_some();
        let text = reply.unwrap_or_else(|| stream::without_events(stdout));
        // A page in the decoded message is not visible on the wire.
        let decoded = proxy::reply_text(&text);
        let had_page = outside.is_some() || decoded.is_some();
        let text = decoded.unwrap_or(text);
        let Some(answer) = answer::answer_of(&text) else {
            let words = text.trim_matches(proxy::space);
            if words.is_empty() && had_page {
                return Err(quit(PAGE, None, spent));
            }
            // pi's events with no reply among them prove no model (node #1034).
            if words.is_empty() && !replied {
                return Err(quit("pi ended with no reply", None, spent));
            }
            return Err(AgentError::NoAnswer {
                stderr,
                stdout: words.to_owned(),
                spent,
            });
        };
        Ok(AgentReply {
            structured: Some(Value::Object(answer)),
            text: Some(text),
            usage,
            cost_usd,
            denials: Vec::new(),
            identity,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn argv_isolates_the_process_and_ends_with_the_prompt() {
        let request = AgentRequest {
            label: "t".into(),
            agent: None,
            prompt: "--do this".into(),
            model: Some("openai-codex/gpt-6-luna".into()),
            thinking: Some("high".into()),
            schema: None,
            allowed_tools: Vec::new(),
            cwd: PathBuf::from("/repo"),
            needs_skills: true,
            extra_read_files: Vec::new(),
            extra_read_dirs: Vec::new(),
        };
        let argv = Pi::argv(&request);
        assert_eq!(
            argv,
            [
                "-p",
                "--mode",
                "json",
                "--no-session",
                "--no-context-files",
                "--no-skills",
                "--no-prompt-templates",
                "--no-approve",
                "--no-extensions",
                "--no-mcp",
                "--tools",
                "read,bash,grep,find,ls",
                "--model",
                "openai-codex/gpt-6-luna",
                "--thinking",
                "high",
                "--",
                "--do this"
            ]
        );
        let bare = AgentRequest {
            model: None,
            thinking: None,
            ..request
        };
        let argv = Pi::argv(&bare);
        assert!(!argv.iter().any(|a| a == "--model" || a == "--thinking"));
    }

    #[test]
    fn large_prompts_move_to_stdin_so_no_argv_element_approaches_e2big() {
        let huge = "x".repeat(160 * 1024);
        let request = AgentRequest {
            label: "big".into(),
            agent: None,
            prompt: huge.clone(),
            model: Some("openai-codex/gpt-6-luna".into()),
            thinking: None,
            schema: None,
            allowed_tools: Vec::new(),
            cwd: PathBuf::from("/repo"),
            needs_skills: true,
            extra_read_files: Vec::new(),
            extra_read_dirs: Vec::new(),
        };
        let (argv, stdin) = Pi::invocation(&request);
        assert!(
            argv.iter().all(|a| a.len() < 128 * 1024),
            "no argv element may exceed Linux MAX_ARG_STRLEN"
        );
        assert!(!argv.iter().any(|a| a == "--"));
        assert_eq!(stdin, huge.as_bytes());

        // Above `32 + 1024` (kills `* -> +` mutant) and up to `32 * 1024` stays in argv; one byte
        // over moves to stdin.
        let mid = AgentRequest {
            prompt: "a".repeat(32 + 1024 + 1),
            ..request.clone()
        };
        let (argv_mid, stdin_mid) = Pi::invocation(&mid);
        assert_eq!(stdin_mid, b"");
        assert_eq!(argv_mid.last().map(String::len), Some(32 + 1024 + 1));

        let at_limit = AgentRequest {
            prompt: "a".repeat(32 * 1024),
            ..request.clone()
        };
        let (argv_at, stdin_at) = Pi::invocation(&at_limit);
        assert_eq!(stdin_at, b"");
        assert_eq!(argv_at.last().map(String::len), Some(32 * 1024));

        let over_limit = AgentRequest {
            prompt: "a".repeat(32 * 1024 + 1),
            ..request
        };
        let (argv_over, stdin_over) = Pi::invocation(&over_limit);
        assert_eq!(stdin_over.len(), 32 * 1024 + 1);
        assert!(!argv_over.iter().any(|a| a == "--"));
    }
}
