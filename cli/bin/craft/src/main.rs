//! `craft`: the command line over craft's review.

mod audit;
mod comment;
mod delta_base;
mod engine_args;
mod engine_map;
mod filing_worker;
mod hook;
mod init;
mod memory;
mod monitor;
mod noted;
mod observed;
mod paged;
mod post;
mod pr;
mod printed;
mod recover;
mod review;
mod run;
mod runs;
mod scratch;
mod settle;
mod shell;
mod steps;
mod triage;
mod unfinished;

use std::num::NonZeroUsize;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand, ValueEnum};

#[derive(Parser)]
#[command(version, about = "craft's review, run from the command line")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Review the changes between a base and HEAD, step by step: each step prints the agents the
    /// host is to run, and the next takes their answers.
    #[command(subcommand)]
    Review(ReviewCommand),
    /// Your review profile of a repository, kept outside it (`~/.craft/projects/<id>/review.toml`):
    /// the integration points whose source a review reads at their deployed revision.
    Init(init::InitArgs),
    /// craft's hooks that run as this binary, each reading the harness's hook input on stdin.
    #[command(subcommand)]
    Hook(HookCommand),
    /// The run store (`~/.craft/runs`): list its runs, show one, sum them, check the store, a
    /// version's retro.
    Runs(runs::RunsArgs),
    /// Browse current runs and their agents, or stored history, without stopping their work.
    Tui(monitor::TuiArgs),
    /// craft's records in the harness's project memory: its own index beside `MEMORY.md`.
    #[command(subcommand)]
    Memory(memory::MemoryCommand),
    /// A pull request's review threads read with `gh`.
    #[command(subcommand)]
    Pr(pr::PrCommand),
    /// Triage review findings into one validated fix plan, step by step: each step prints the
    /// agents the host is to run, and the next takes their answers.
    #[command(subcommand)]
    Triage(triage::TriageCommand),
    /// Audit a whole project, step by step: its tracked files read whole by each lens of their
    /// language's profile, its findings at Medium and above verified; each step prints the agents
    /// the host is to run, and the next takes their answers.
    #[command(subcommand)]
    Audit(audit::AuditCommand),
    /// A position the Workflow tool reports in a built engine (`workflow.js:<line>:<column>`), read
    /// back to the source file and line it was written at.
    EngineMap(engine_map::EngineMapArgs),
    #[command(name = "__craft-file-run", hide = true)]
    FileRun,
    /// The mutants' worker a review's start leaves running beside its lens rounds.
    #[command(name = "__craft-mutants", hide = true)]
    Mutants { dir: std::path::PathBuf },
}

#[derive(Subcommand)]
enum HookCommand {
    /// After a Bash call opened a pull request: say when the run store holds no finished full
    /// craft review of its head. Prints the `PostToolUse` output or nothing, and always exits 0.
    PrOpened(hook::PrOpenedArgs),
    /// Before a shell command publishes to a pull request (`gh pr comment`, `gh pr review`, a
    /// `gh api` POST of a review or a comment): refuse it while the PR's head carries fix commits
    /// no craft:review run has read. Prints the `PreToolUse` refusal, a line when it could not
    /// check, or nothing, and always exits 0.
    PrReply(hook::PrReplyArgs),
    /// At a session's start: what the repo's declared roles or work rules mean for craft's tools.
    /// Prints the `SessionStart` output or nothing, and always exits 0.
    SessionStart,
    /// On a human's prompt asking for review work: how to run it with craft's tools. Prints the
    /// `UserPromptSubmit` output or nothing, and always exits 0.
    UserPrompt,
    /// To a subagent of a session that asked for review work: its part. Prints the
    /// `SubagentStart` output or nothing, and always exits 0.
    SubagentStart,
    /// When the main session dispatches the repo's own reviewer agent: run craft's review beside
    /// it. Prints the `PreToolUse` output or nothing, never blocks, and always exits 0.
    ReviewerDispatch,
    /// The OpenCode plugin's work hook on one user message: prints the lines to add, or nothing,
    /// and always exits 0.
    OpencodeMessage,
    /// The OpenCode plugin's work hook on a session's compaction: logs it, prints nothing.
    OpencodeCompacted,
}

#[derive(Subcommand)]
enum ReviewCommand {
    /// Open a run: compute the diff and print the first tasks.
    Start(Box<steps::StartCommand>),
    /// Hand in the answers to a run's pending tasks and print what comes next.
    Submit(engine_args::Resumed<steps::SubmitArgs>),
    /// Print where a run stands.
    Status(steps::StatusArgs),
    /// Keep a round's degraded notes in the run as they arise, for its next submit to take.
    Note(noted::NoteArgs),
    /// File the INCOMPLETE record of a run the binary never finished, for a driver that runs no
    /// process of its own.
    Unfinished(unfinished::UnfinishedArgs),
    /// Print how a run ended whose step the driver lost, as its status says it: a run the binary
    /// ended as it left it, its record filed again when it did not land; one it did not, filed
    /// INCOMPLETE; one whose status cannot be read, its completion unknown.
    Recover(recover::ReviewRecoverArgs),
    /// Publish a finished run's findings on its branch's pull request, as `start --comment` does
    /// when the run finishes: the defects posted with `gh`, the doubtful ones listed in the report.
    Comment(comment::CommentCommand),
    /// Post one doubtful finding the reviewer chose, read by its number from the review run's
    /// record, on the pull request — as a question to the author or as a defect — with the
    /// craft-finding marker, and record the choice in that record.
    Post(post::PostArgs),
    /// Run only the mechanical gate over the change and print how it came out: no run, no lens,
    /// no record (a launcher's one gate for a workspace whose parts it reviews with `--no-gate`).
    Gate(steps::GateArgs),
    /// Print where a delta from the commit `--base` starts, as the lenses read it: the synthetic
    /// base when the branch merged its trunk since (kept under `refs/craft/delta/`, a ref a later
    /// call lets go once a week old), else where that commit and `HEAD` meet; and the seam files,
    /// with the command that shows the merged side's change of each. One JSON object. It reads the
    /// checkout `--cwd` names: run it in the checkout being judged.
    DeltaBase(delta_base::DeltaBaseArgs),
    /// Run one probe agent end to end through a backend, with the progress view.
    Probe(ReviewArgs),
    /// Run the whole review in one command: the binary drives its steps itself, each task run as
    /// its own process of the host's CLI (`codex exec`, `pi -p`, `opencode run`, `agy`), and prints the verdict.
    Run(Box<run::RunArgs>),
    /// Print the page of a step `--paged` wrote, from an offset in UTF-16 code units on: the
    /// Claude Code driver reads a large step this way, a page at a time.
    Page(paged::PageArgs),
}

/// Which way an agent is run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Backend {
    /// The `claude` CLI, one subprocess per agent.
    ClaudeCode,
    /// The Anthropic API directly (not implemented yet).
    AnthropicApi,
}

#[derive(Debug, clap::Args)]
pub struct ReviewArgs {
    /// The repository to review.
    #[arg(long, default_value = ".")]
    pub cwd: PathBuf,
    /// What the changes are measured against.
    #[arg(long, default_value = "origin/main")]
    pub base: String,
    #[arg(long, value_enum, default_value_t = Backend::ClaudeCode)]
    pub backend: Backend,
    /// Where the result goes as JSON; stdout when absent.
    #[arg(long)]
    pub out: Option<PathBuf>,
    /// At most this many agents at once.
    #[arg(long, default_value = "4")]
    pub concurrency: NonZeroUsize,
    /// One line per event instead of the live view (the default when stderr is not a terminal).
    #[arg(long)]
    pub plain: bool,
    /// An agent spec as JSON; the built-in probe agent when absent.
    #[arg(long)]
    pub spec: Option<PathBuf>,
    /// craft's plugin root, loaded by every agent; found above the executable when absent.
    #[arg(long, env = "CRAFT_ROOT")]
    pub craft_root: Option<PathBuf>,
    /// The `claude` CLI to run.
    #[arg(long, default_value = "claude")]
    pub claude: PathBuf,
}

#[tokio::main]
async fn main() -> ExitCode {
    let outcome = dispatch().await;
    finish(outcome).await
}

async fn dispatch() -> anyhow::Result<ExitCode> {
    let cli = Cli::parse();
    match cli.command {
        Command::Review(ReviewCommand::Probe(args)) => review::run(args).await,
        Command::Review(ReviewCommand::Start(mut args)) => {
            let given = args.engine_args.is_some();
            engine_args::judged(
                "review",
                given,
                engine_args::review_start(&mut args)?,
                || steps::start(&args),
            )
        }
        Command::Review(ReviewCommand::Submit(args)) => {
            let given = args.engine_args.is_some();
            engine_args::judged("review", given, engine_args::review_resume(&args)?, || {
                steps::submit(&args.submit)
            })
        }
        Command::Review(ReviewCommand::Status(args)) => steps::status(&args),
        Command::Review(ReviewCommand::Note(args)) => noted::note(&args),
        Command::Review(ReviewCommand::Unfinished(args)) => {
            unfinished::unfinished(unfinished::Kind::Review, &args)
        }
        Command::Review(ReviewCommand::Recover(args)) => recover::review(&args),
        Command::Review(ReviewCommand::Comment(mut args)) => {
            let given = args.engine_args.is_some();
            engine_args::judged(
                "review",
                given,
                engine_args::review_comment(&mut args)?,
                || comment::comment(&args.comment),
            )
        }
        Command::Review(ReviewCommand::Post(args)) => post::post(&args),
        Command::Review(ReviewCommand::DeltaBase(args)) => delta_base::delta_base(&args),
        Command::Review(ReviewCommand::Gate(mut args)) => {
            let given = args.engine_args.is_some();
            engine_args::judged(
                "review",
                given,
                engine_args::review_gate(&mut args)?,
                || steps::gate(&args),
            )
        }
        Command::Review(ReviewCommand::Page(args)) => paged::page_of(&args),
        Command::Review(ReviewCommand::Run(args)) => run::run(*args).await,
        Command::Init(args) => init::init(&args),
        Command::Hook(HookCommand::PrOpened(args)) => hook::pr_opened(&args),
        Command::Hook(HookCommand::PrReply(args)) => hook::pr_reply(&args),
        Command::Runs(args) => runs::runs(&args),
        Command::Tui(args) => monitor::tui(&args),
        Command::Memory(cmd) => memory::memory(&cmd),
        Command::Pr(cmd) => pr::pr(&cmd),
        Command::Triage(cmd) => triage::triage(cmd).await,
        Command::Audit(cmd) => audit::audit(cmd).await,
        Command::EngineMap(args) => engine_map::engine_map(&args),
        Command::FileRun => filing_worker::worker(),
        Command::Mutants { dir } => {
            craft_review::gate::mutants::work(&dir)?;
            Ok(std::process::ExitCode::SUCCESS)
        }
        Command::Hook(HookCommand::SessionStart) => hook::role_hook(hook::RoleHook::SessionStart),
        Command::Hook(HookCommand::UserPrompt) => hook::role_hook(hook::RoleHook::UserPrompt),
        Command::Hook(HookCommand::SubagentStart) => hook::role_hook(hook::RoleHook::SubagentStart),
        Command::Hook(HookCommand::ReviewerDispatch) => {
            hook::role_hook(hook::RoleHook::ReviewerDispatch)
        }
        Command::Hook(HookCommand::OpencodeMessage) => {
            hook::role_hook(hook::RoleHook::OpencodeMessage)
        }
        Command::Hook(HookCommand::OpencodeCompacted) => {
            hook::role_hook(hook::RoleHook::OpencodeCompacted)
        }
    }
}

/// Whether `e` refuses an argument: the error of a value the run itself judges, which exits 2.
pub(crate) fn refuses_argument(e: &anyhow::Error) -> bool {
    e.downcast_ref::<craft_review::Error>()
        .is_some_and(craft_review::Error::refuses_argument)
        || e.downcast_ref::<craft_triage::TriageError>()
            .is_some_and(craft_triage::TriageError::refuses_argument)
        || e.downcast_ref::<craft_audit::AuditError>()
            .is_some_and(craft_audit::AuditError::refuses_argument)
}

async fn finish(outcome: anyhow::Result<ExitCode>) -> ExitCode {
    finish_with(outcome, &settle::EXIT).await
}

async fn finish_with(outcome: anyhow::Result<ExitCode>, exit: &settle::Exit) -> ExitCode {
    // The outcome is reported first, so a settle that panicked cannot swallow its error.
    let code = report(outcome);
    // Every way out — a stop, an error, a finished run — waits out the grace of the agents'
    // groups, so their SIGKILL is sent before craft is gone.
    exit.wait().await;
    code
}

fn report(outcome: anyhow::Result<ExitCode>) -> ExitCode {
    report_to(outcome, &mut std::io::stdout().lock())
}

/// [`report`], what a driver reads of an error — a busy step's line — written to `out`.
fn report_to(outcome: anyhow::Result<ExitCode>, out: &mut impl std::io::Write) -> ExitCode {
    match outcome {
        Ok(code) => code,
        Err(e) => {
            // Whatever the error quotes — a path, an argument, a tool's output —, no line of it
            // passes for a line of its own (`craft: …`, or a `{` an events reader takes for an
            // event): each line after the first is indented, and a control or reordering
            // character is shown escaped, never reaching the terminal nor cutting what follows
            // ([`craft_review::plain::escaped_lines`]).
            #[expect(clippy::print_stderr, reason = "the top-level error report of a CLI")]
            {
                eprintln!(
                    "craft: {}",
                    craft_review::plain::escaped_lines(&format!("{e:#}"))
                );
            }
            // A step another process held the run from is printed for its driver to try again,
            // and exits apart from a failure, which it would recover as a lost step.
            if let Some(busy) = run::busy_printed(&e) {
                return match crate::printed::write_line(out, &busy) {
                    Ok(()) => ExitCode::from(run::BUSY_EXIT),
                    Err(_) => ExitCode::FAILURE,
                };
            }
            // A refused argument exits as clap's own usage errors do, so a host tells it from a
            // failure (realm @nick/craft, node #523).
            if refuses_argument(&e) {
                ExitCode::from(2)
            } else {
                ExitCode::FAILURE
            }
        }
    }
}

#[cfg(test)]
#[path = "main_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "skill_flags_tests.rs"]
mod skill_flags_tests;
