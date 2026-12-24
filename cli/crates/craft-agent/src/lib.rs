//! One agent run through a backend, and many under a concurrency cap.
//!
//! A backend turns an [`AgentRequest`] into an [`AgentReply`]: the shaped answer when a schema was
//! given, the final text, and what the run spent. [`claude_code::ClaudeCode`] runs the `claude` CLI,
//! [`codex::Codex`] the `codex` CLI, [`pi::Pi`] the `pi` CLI and [`opencode::OpenCode`] the
//! `opencode` CLI, one subprocess per agent; [`runner`] runs many, paced per model ([`pace`]);
//! [`anthropic_api::AnthropicApi`] is a stub until the API backend lands.

pub mod agy;
pub mod anthropic_api;
pub mod claude_code;
pub mod codex;
pub mod opencode;
pub mod pace;
pub mod pi;
mod process_group;
mod proxy;
mod reply;
pub mod runner;
mod subprocess;

use std::future::Future;
use std::path::PathBuf;

pub use process_group::{settle_stops, stops_pending};
pub use reply::{AgentReply, Identity, Spent, Tally, Usage, price};

/// One agent to run.
#[derive(Debug, Clone, PartialEq)]
pub struct AgentRequest {
    /// Names the agent in events and errors.
    pub label: String,
    /// The host's own agent to run as; a backend with no named agents ignores it.
    pub agent: Option<String>,
    /// Sent to the agent as its first user turn.
    pub prompt: String,
    /// The backend's own default when absent.
    pub model: Option<String>,
    /// How hard the model thinks, as the backend names its levels; the backend's own default when
    /// absent, and a backend with no such setting ignores it.
    pub thinking: Option<String>,
    /// When present, the agent must answer with a value of this JSON Schema.
    pub schema: Option<serde_json::Value>,
    /// Tool uses allowed without a prompt; every other use is refused.
    pub allowed_tools: Vec<String>,
    /// Where the agent runs.
    pub cwd: PathBuf,
    /// Whether this request still needs read access to craft's installed `skills/` directory
    /// (true by default so callers that do not opt out stay safe; false only when craft knows all
    /// rubrics are inlined and no external skill or consumer agent body remains).
    pub needs_skills: bool,
    /// Trusted, host-owned read-only files outside `cwd` that a backend may allow the agent to
    /// read individually (such as the run's `consumers.json`). Callers must populate this only
    /// from trusted host layout — never from paths scraped out of untrusted prompt or repository
    /// text.
    pub extra_read_files: Vec<PathBuf>,
    /// Trusted, host-owned read-only directories outside `cwd` prepared specifically for this run
    /// (such as this run's `context.sources.prepared[].dir` entries). Callers must populate this
    /// only from trusted host state — never the shared sources cache root, never `~/.craft/runs/`,
    /// and never paths scraped out of untrusted prompt or repository text.
    pub extra_read_dirs: Vec<PathBuf>,
}

/// Why a run gave no answer.
#[derive(Debug, thiserror::Error)]
pub enum AgentError {
    #[error("could not start `{command}`: {source}")]
    Spawn {
        command: String,
        #[source]
        source: std::io::Error,
    },
    #[error("talking to the agent process failed: {0}")]
    Io(#[from] std::io::Error),
    #[error("timed out after {0:?}")]
    TimedOut(std::time::Duration),
    #[error("exited with {code:?}: {stderr}")]
    Exit { code: Option<i32>, stderr: String },
    #[error("the reply is unreadable: {0}")]
    Unreadable(#[source] serde_json::Error),
    #[error("the reply is not a JSON object")]
    NotAnObject,
    #[error("the agent's turn failed ({subtype})")]
    Failed { subtype: String },
    #[error("a schema was given but the reply carries no structured object")]
    NoStructuredOutput,
    #[error("the {backend} backend is not implemented yet")]
    NotYet { backend: &'static str },
    /// A host CLI's failed exit, both streams kept: a missing login or a usage limit may be said
    /// on either. Its message is stderr, else stdout when stderr is empty.
    #[error("exited with {code:?}: {}", if stderr.is_empty() { stdout } else { stderr })]
    Quit {
        code: Option<i32>,
        stderr: String,
        stdout: String,
        /// The message of each error event it printed, for a host that prints them: opencode's
        /// error events; pi's failed final message, or on a failed exit what it printed with no
        /// event at all (no turn ran). Empty for another, and where it printed none.
        errors: Vec<String>,
        /// What each opencode `error` event marked apart from its words, 1:1 beside `errors`
        /// (`opencode::stream::Marks`). Empty for non-opencode hosts and where none was printed.
        marks: Vec<opencode::stream::Marks>,
        /// What its host still said it spent before it failed; boxed, so the error stays small.
        spent: Box<Spent>,
    },
    /// A host CLI that exited cleanly with no answer to read; `spent`, what its host still said it
    /// spent.
    #[error("gave no answer")]
    NoAnswer {
        stderr: String,
        stdout: String,
        spent: Spent,
    },
    /// A host CLI that exited cleanly with no answer after the host refused tool uses its agent
    /// made (`denials`); `looked`, another of its tool uses went through; `cwd`, the directory its
    /// tool uses ran in, against which a relative target is read. Whether it could not look — asked
    /// again, it meets the same refusal — or a refusal was incidental to why it gave none is the
    /// caller's to judge, which knows the task's own files (realm @nick/craft, node #857).
    #[error("gave no answer; the host denied {}", opencode::stream::said_once(denials).join("; "))]
    Denied {
        denials: Vec<opencode::stream::Denial>,
        looked: bool,
        cwd: PathBuf,
        stderr: String,
        stdout: String,
        /// What its host still said it spent; boxed, so the error stays small.
        spent: Box<Spent>,
    },
    /// The process a delegated run hands its tasks to stopped answering — its input ended or a
    /// task could not be handed to it: no later task can answer either.
    #[error("the process that runs the tasks stopped answering: {0}")]
    HostGone(String),
    /// The provider kept refusing for its request rate, one run at a time, past the pace's bound
    /// (`pace.rs`): the batch starts nothing more (realm @nick/craft, node #889).
    #[error("the provider kept refusing for its request rate: {0}")]
    RateRefused(String),
    /// Never started: the batch was stopped before its turn came.
    #[error("not started: the batch was stopped before it")]
    NotStarted,
}

/// Runs one agent.
pub trait AgentBackend: Send + Sync {
    fn run(
        &self,
        request: &AgentRequest,
    ) -> impl Future<Output = Result<AgentReply, AgentError>> + Send;
}
