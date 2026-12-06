//! The arguments of `craft triage start | submit | status`.

use std::path::PathBuf;

/// `craft triage start` as the command line takes it: the triage's arguments, and the triage
/// engine's when its driver hands them on.
#[derive(Debug, clap::Args)]
pub struct StartCommand {
    #[command(flatten)]
    pub start: StartArgs,
    /// The triage engine's arguments, a JSON object, as a file or `-` for stdin: the triage's
    /// options taken from them, judged as the engine takes them (`crate::engine_args`), in place
    /// of the flags they stand for.
    #[arg(long, value_name = "FILE", conflicts_with_all = [
        "report", "pr", "base", "pr_base", "repo", "prior_ledger", "prior_decisions",
        "no_recall", "recall_degraded",
    ])]
    pub engine_args: Option<PathBuf>,
}

#[derive(Debug, clap::Args)]
pub struct StartArgs {
    /// The checkout the session runs in.
    #[arg(long, default_value = ".")]
    pub cwd: PathBuf,
    /// Where the triage keeps its state; a new directory under ~/.craft/runs/cli when absent.
    #[arg(long)]
    pub run_dir: Option<PathBuf>,
    /// A report file of any review engine to gather the findings from.
    #[arg(long, default_value = "")]
    pub report: String,
    /// A pull request whose review threads to gather the findings from.
    #[arg(long, default_value = "")]
    pub pr: String,
    /// The ref the findings were generated against (the reviewed head); the validators read it.
    #[arg(long, default_value = "")]
    pub base: String,
    /// The commit the PR forks from, where "not this PR's" must be shown.
    #[arg(long, default_value = "")]
    pub pr_base: String,
    /// The repository the findings are in, when it is not the one `--cwd` names.
    #[arg(long, default_value = "")]
    pub repo: String,
    /// A prior ledger (a JSON list of `{stable_id, verdict, reason}`), as a file or `-`.
    #[arg(long)]
    pub prior_ledger: Option<PathBuf>,
    /// The launcher's records (`priorDecisions`), as a file or `-`.
    #[arg(long)]
    pub prior_decisions: Option<PathBuf>,
    /// The prior ledger's JSON text as the engine's arguments gave it, read in place of
    /// `--prior-ledger`.
    #[arg(skip)]
    pub prior_ledger_text: Option<String>,
    /// The launcher's records' JSON text as the engine's arguments gave it, read in place of
    /// `--prior-decisions`.
    #[arg(skip)]
    pub prior_decisions_text: Option<String>,
    /// Recall nothing: only the launcher's own records apply.
    #[arg(long)]
    pub no_recall: bool,
    /// Why the launcher's recall was incomplete, kept in the plan and record.
    #[arg(long, requires = "no_recall", require_equals = true, value_parser = crate::steps::recall_note)]
    pub recall_degraded: Option<String>,
    /// File the run's record under this craft version, as the triage engine's own run: written
    /// into the run store (`~/.craft/runs`) by the binary itself when the run ends. Absent,
    /// `triage start` files nothing; `triage run` uses the binary's own version.
    #[arg(long, value_name = "CRAFT_VERSION")]
    pub record: Option<String>,
    /// The craft plugin root the record is stamped with (`craftCommit`), when it is not the one
    /// above the binary.
    #[arg(long, requires = "record")]
    pub record_root: Option<PathBuf>,
}

#[derive(Debug, clap::Args)]
pub struct SubmitArgs {
    /// The triage's run directory.
    #[arg(long)]
    pub run: PathBuf,
    /// The answers as one JSON object by task id; read from the answer files when absent.
    #[arg(long)]
    pub answers: Option<PathBuf>,
    /// How the host ran this step's tasks weaker than asked, one note each.
    #[arg(long)]
    pub degraded: Vec<String>,
    /// The account's usage limit, as an agent's error or short answer said it: the run keeps the
    /// answers that came in and stops, its unanswered tasks held; once the limit resets,
    /// `--resume` goes on with the run.
    #[arg(long)]
    pub limit: Option<String>,
    /// The host resumes a run it lost: an answer missing now is handed out again rather than
    /// counted as a failed attempt; a finished run whose record did not land files it again.
    #[arg(long)]
    pub resume: bool,
    /// A task whose agent the host abandoned at its deadline; repeatable. It fails at once and is
    /// not handed out again.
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
}

#[derive(Debug, clap::Args)]
pub struct StatusArgs {
    /// The triage's run directory.
    #[arg(long)]
    pub run: PathBuf,
}
