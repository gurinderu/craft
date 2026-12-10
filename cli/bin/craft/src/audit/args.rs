//! The arguments of `craft audit start | submit | status`.

use std::num::{NonZeroU64, NonZeroUsize};

/// The gate's budget when none is given: [`craft_audit::step::GATE_BUDGET`].
const GATE_SECONDS: NonZeroU64 = match NonZeroU64::new(craft_audit::step::GATE_BUDGET.as_secs()) {
    Some(n) => n,
    None => NonZeroU64::MIN,
};
use std::path::PathBuf;

/// `craft audit start` as the command line takes it: the audit's arguments, and the audit
/// engine's when its driver hands them on.
#[derive(Debug, clap::Args)]
pub struct StartCommand {
    #[command(flatten)]
    pub start: StartArgs,
    /// The audit engine's arguments, a JSON object, as a file or `-` for stdin: the audit's
    /// options taken from them, judged as the engine takes them (`crate::engine_args`), in place
    /// of the flags they stand for.
    #[arg(long, value_name = "FILE", conflicts_with_all = [
        "cwd", "path", "batch_bytes", "lens_agents", "no_gate", "no_dimensions", "prior_decisions",
        "no_recall", "recall_degraded",
    ])]
    pub engine_args: Option<PathBuf>,
}

#[derive(Debug, clap::Args)]
pub struct StartArgs {
    /// A directory inside the repository to audit; the audit reads from the repository's root.
    #[arg(long, default_value = ".")]
    pub cwd: PathBuf,
    /// Where the audit keeps its state; a new directory under ~/.craft/runs/cli when absent.
    #[arg(long)]
    pub run_dir: Option<PathBuf>,
    /// Audit only the tracked files under this path, from the repository's root; repeatable.
    /// Absent, the whole project.
    #[arg(long)]
    pub path: Vec<String>,
    /// The bytes of whole files one lens agent reads at most; a larger file is read alone.
    #[arg(long, default_value = "150000")]
    pub batch_bytes: NonZeroU64,
    /// The lens agents one pass buys at most, in order; the files of the rest are named unread
    /// and a resume reads them. Absent, one agent of each lens over each batch.
    #[arg(long)]
    pub lens_agents: Option<NonZeroUsize>,
    /// craft's plugin root, whose skills the prompts name; found above the executable when absent.
    #[arg(long, env = "CRAFT_ROOT")]
    pub craft_root: Option<PathBuf>,
    /// File the audit's record under this craft version: written into the run store
    /// (`~/.craft/runs`) by the binary itself when a pass ends. Absent, `audit start` files
    /// nothing; `audit run` uses the binary's own version.
    #[arg(long, value_name = "CRAFT_VERSION")]
    pub record: Option<String>,
    /// The craft plugin root the record is stamped with (`craftCommit`), when it is not the one
    /// above the binary.
    #[arg(long, requires = "record")]
    pub record_root: Option<PathBuf>,
    /// Run no mechanical gate: clippy and `nix flake check` build the project's code (build
    /// scripts, proc macros, flake checks and a flake dev shell's `shellHook` run as you), so skip
    /// them for a checkout you do not trust; the report names the gate as skipped.
    #[arg(long)]
    pub no_gate: bool,
    /// How many seconds the mechanical gate may run in all; a tool it cuts short leaves its track
    /// unknown, never red.
    #[arg(long, value_name = "SECONDS", default_value_t = GATE_SECONDS, conflicts_with = "no_gate")]
    pub gate_budget: NonZeroU64,
    /// Run no dimension — none of the agents that judge the whole scope at once (architecture,
    /// dead code, duplication, test health and, with Rust, its security, Miri, semver, build matrix,
    /// dependency, unused-crate, crate-decomposition, test-coverage and inter-crate contract
    /// checks); the report names them as skipped.
    #[arg(long)]
    pub no_dimensions: bool,
    /// Decision, question and rule records as a JSON file (or - for stdin), added to recall.
    #[arg(long)]
    pub prior_decisions: Option<PathBuf>,
    /// The launcher's records as the engine's arguments gave them, in place of `--prior-decisions`.
    #[arg(skip)]
    pub prior_decisions_value: Option<serde_json::Value>,
    /// Recall nothing: only the launcher's own records apply.
    #[arg(long)]
    pub no_recall: bool,
    /// Why the launcher's recall was incomplete, kept in the report and record.
    #[arg(long, requires = "no_recall", require_equals = true, value_parser = crate::steps::recall_note)]
    pub recall_degraded: Option<String>,
}

#[derive(Debug, clap::Args)]
pub struct SubmitArgs {
    /// The audit's run directory.
    #[arg(long)]
    pub run: PathBuf,
    /// The answers as one JSON object by task id; read from the answer files when absent.
    #[arg(long)]
    pub answers: Option<PathBuf>,
    /// How the host ran this step's tasks weaker than asked, one note each.
    #[arg(long)]
    pub degraded: Vec<String>,
    /// The account's usage limit, as an agent's error or short answer said it: the audit keeps
    /// the answers that came in and stops, its pending tasks held.
    #[arg(long)]
    pub limit: Option<String>,
    /// Resume: a missing answer is handed out again rather than counted; a finished audit reads
    /// the files it left unread, or files again a record that did not land.
    #[arg(long)]
    pub resume: bool,
    /// A task whose agent the host abandoned at its deadline; repeatable. It fails at once and its
    /// files stay unread until a resume.
    #[arg(long)]
    pub abandoned: Vec<String>,
    /// The error a task that gave no answer met, as its host reported it, as `<task id>=<line>`;
    /// repeatable. The task's failure names it rather than only the missing answer.
    #[arg(long = "host-error")]
    pub host_errors: Vec<String>,
    /// What the Claude Code driver saw of this round's tasks, as one JSON object
    /// (`craft_step::claude::observed`): the binary derives from it the degraded notes, the tasks
    /// abandoned at their deadline and the agents that could not launch.
    #[arg(long)]
    pub observed: Option<String>,
    /// The craft plugin directory this invocation runs: an audit whose installation moved since
    /// its start binds its tasks from now on against this one; absent, the saved one is kept.
    #[arg(long, env = "CRAFT_ROOT")]
    pub craft_root: Option<PathBuf>,
}

#[derive(Debug, clap::Args)]
pub struct StatusArgs {
    /// The audit's run directory.
    #[arg(long)]
    pub run: PathBuf,
}
