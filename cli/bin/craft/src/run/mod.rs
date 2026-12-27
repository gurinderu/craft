//! `craft review run --backend codex|pi|opencode|agy`: the whole review in one command, the binary
//! itself driving its step protocol (realm @nick/craft, nodes #453, #499) — each task run as its
//! own process of the host's CLI, under one concurrency limit, the answers handed in, until the
//! verdict. Progress goes to stderr, as lines or, with `--events json`, as events (#506); the
//! answer — the `## Verdict` block — to stdout. It exits 0 on a run whose work was whole (or that
//! had nothing to review), 1 on one cut short or stopped, 2 on an argument or a host refused
//! before anything ran.

mod agy;
mod args;
mod attempt;
pub(crate) mod audit;
#[cfg(test)]
mod blocked_tests;
mod deadline;
mod delegate;
mod drive;
#[cfg(test)]
mod drive_tests;
mod ending;
mod events;
mod findings;
mod host;
mod identity;
mod limit;
mod lock;
#[cfg(test)]
pub(crate) use lock::Waiting;
pub(crate) use lock::{BUSY_EXIT, Busy, busy_printed, locked, not_held, wait};
#[cfg(test)]
pub(crate) mod locked_tests;
#[cfg(test)]
pub(crate) mod marked_tests;
mod models;
mod monitor;
mod opencode;
mod outcome;
mod paced;
mod package;
mod pinned;
mod preflight;
mod prepare;
mod protocol;
mod provider;
mod rate;
mod reads;
mod recovered;
mod refiled;
mod report;
mod rerun;
mod round;
mod round_ledger;
mod stepped;
mod stop_filed;
mod untaken;
pub(crate) use stepped::{terminal, unfiled};
mod task;
mod telemetry;
#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;
mod there;
pub(crate) mod triage;
mod waits;
mod watch;

// The workspace's one way to write an executable a test then runs.
#[cfg(test)]
#[path = "../../../../test-support/exe.rs"]
pub(crate) mod exe;
// A checkout cloned without symlinks.
#[cfg(test)]
#[path = "../../../../test-support/linkless.rs"]
mod linkless;
// A test's own processes, told apart from a pid reused by another.
#[cfg(all(test, target_os = "linux"))]
#[path = "../../../../test-support/ours.rs"]
pub(crate) mod ours;
// The workspace's one CPU clock for a test that bounds a timing of its work.
#[cfg(test)]
#[path = "../../../../test-support/cpu.rs"]
pub(crate) mod cpu;
// A run directory reached through a symbolic link and `..`.
#[cfg(all(test, unix))]
#[path = "../../../../test-support/linked_run.rs"]
pub(crate) mod linked_run;

use std::io::Write;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::steps::StartArgs;
use anyhow::Result;
use args::{concurrency_of, host_of, root_among};
use clap::ValueEnum;
use drive::Driver;
use events::{Event, Sink};
use host::Host;
use identity::Identity;
use protocol::InProcess;
use round::RoundCtx;

/// The host CLI a review's tasks run in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum HostKind {
    /// `codex exec`, read-only and ephemeral, one per task.
    Codex,
    /// Google Antigravity CLI, one headless process per task.
    Agy,
    /// `pi -p`, isolated and with read-only tools, one per task.
    Pi,
    /// Craft's read-only agents: one `opencode run` per task, or a child session with `--delegate`.
    #[value(name = "opencode")]
    OpenCode,
}

/// How progress is written to stderr.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum EventFormat {
    /// One JSON object per line (`events::Event`).
    Json,
}

#[derive(Debug, clap::Args)]
pub struct RunArgs {
    #[command(flatten)]
    pub host: HostArgs,
    #[command(flatten)]
    pub start: StartArgs,
    /// Resume the run in this directory rather than start one — or, with `--comment`, publish
    /// that finished run on its pull request.
    #[arg(long, conflicts_with = "run_dir")]
    pub run: Option<PathBuf>,
}

/// Host execution shared by native review and triage (realm @nick/craft, node #616).
#[derive(Debug, clap::Args)]
pub struct HostArgs {
    /// The host CLI each task runs in; its login is the host's own.
    #[arg(long, value_enum)]
    pub backend: HostKind,
    /// At most this many task processes at once, 1 to 16; absent, `CRAFT_<HOST>_CONCURRENCY`
    /// (`CODEX`, `PI`, `OPENCODE`, `AGY`), else 4.
    #[arg(long, value_parser = clap::value_parser!(u8).range(1..=16))]
    pub concurrency: Option<u8>,
    /// The host's model for the binary's Claude tiers: one name for every tier (on agy, verified
    /// lower tiers are derived from `agy models`), or `opus=<model>,sonnet=<model>,haiku=<model>`
    /// (any of them; opencode's as `provider/model`); absent, `CRAFT_<HOST>_MODELS`, else the
    /// host's own configured model.
    #[arg(long)]
    pub models: Option<String>,
    /// pi only: how hard each tier's model thinks — one level for every tier, or
    /// `opus=<level>,sonnet=<level>,haiku=<level>` (any of them), a level one of off, minimal,
    /// low, medium, high, xhigh, max; absent, `CRAFT_PI_THINKING`, else opus high, sonnet medium,
    /// haiku low. A model `--models` names with its own `:<level>` keeps it.
    #[arg(long)]
    pub thinking: Option<String>,
    /// The host CLI to run; absent, `CRAFT_<HOST>_BIN`, else `codex`, `pi`, `opencode` or `agy` on the
    /// PATH.
    #[arg(long)]
    pub host_bin: Option<PathBuf>,
    /// Progress as events on stderr rather than lines: `json`, one object per line.
    #[arg(long, value_enum)]
    pub events: Option<EventFormat>,
    /// opencode only, with `--events json`: hand each task to the process that runs this command
    /// as a `task` event and read its reply from stdin, one JSON line `{"key":n,"text":…}` or
    /// `{"key":n,"error":…}` — the OpenCode plugin runs each as a child session. No `opencode`
    /// is run.
    #[arg(long)]
    pub delegate: bool,
    /// With `--delegate`: the agents the delegating OpenCode lists, comma-separated. Without
    /// `review-task` the review refuses; a task whose own agent is not listed runs on
    /// `review-task`, said degraded.
    #[arg(long, requires = "delegate")]
    pub agents: Option<String>,
    /// Dispatch the first task of each model without trying that model first: by default each
    /// model the tasks name is asked for one word before its first task, and a model its provider
    /// refuses stops the run there.
    #[arg(long)]
    pub no_preflight: bool,
}

/// The answer of a run, review, triage or audit, on `out`. The backstop of every part of it: what
/// an agent, a host or a tool wrote never reaches the terminal as an escape, whichever part carried
/// it ([`craft_review::plain::block`]) — the verbatim tool finding titles of the memory part
/// included, a title holding control characters an edge no record is matched by.
fn say(out: &mut dyn Write, text: &str) -> Result<()> {
    writeln!(out, "{}", craft_review::plain::block(text))?;
    Ok(())
}

/// How a run ends, refused or driven: its answer on stdout, its last event offered to the queue
/// with the rest, and the exit once what was offered is written or the exit wait is over (realm
/// @nick/craft, node #690).
fn ended(sink: &Sink, answer: &str, result: Event, code: u8) -> Result<ExitCode> {
    sink.emit(result);
    say(&mut std::io::stdout().lock(), answer)?;
    sink.finish();
    Ok(ExitCode::from(code))
}

/// Why a resume (`--run`) is refused before any step, if it is.
fn resume_refused(args: &RunArgs) -> Option<String> {
    let run = args.run.as_deref()?;
    if args.start.all_lenses {
        // A resume keeps the lenses its start chose: the flag would read as taken and not be.
        return Some(
            "--all-lenses goes with a start: a resumed run keeps the lenses it started with".into(),
        );
    }
    // A directory that holds no run is refused as the triage's and the audit's are: there is
    // nothing to recover, nor to file. One that does not exist is answered by the loop, which says
    // there is no run directory there.
    (run.is_dir() && !run.join("state.json").exists())
        .then(|| format!("{} holds no run (no state.json) to resume", run.display()))
}

/// A refusal before anything ran: its answer and the last event, exit 2.
fn refused(sink: &Sink, why: &str) -> Result<ExitCode> {
    ended(
        sink,
        &report::stopped_answer(&format!("review: {why}. Nothing ran.")),
        Event::result(None, None, (false, 2)),
        2,
    )
}

/// A stop signal caught before anything ran: its answer and the last event, with the signal's exit.
fn stopped_before_start(sink: &Sink, code: u8) -> Result<ExitCode> {
    ended(
        sink,
        &report::stopped_answer(&format!(
            "review run was stopped by a signal (exit {code}). Nothing ran."
        )),
        Event::result(None, None, (false, code)),
        code,
    )
}

/// Why host readiness did not complete: either refused or cut short by a stop signal.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ReadyError {
    Refused(String),
    Signalled(u8),
}

/// Completes with the signal's exit code once `stop` carries one; pends forever if the sender
/// drops without signalling.
pub(super) async fn wait_stop(stop: &mut tokio::sync::watch::Receiver<Option<u8>>) -> u8 {
    if let Ok(code) = stop.wait_for(Option::is_some).await
        && let Some(code) = *code
    {
        return code;
    }
    std::future::pending().await
}

/// The host and what it runs with, or why it cannot be used: opencode is asked first which
/// agents it has — or, with `--delegate`, takes those `--agents` names and runs no opencode.
/// The root is the one given, else the one a resumed run `saved` ([`root_among`]).
async fn ready(
    args: &HostArgs,
    roots: (Option<&Path>, Option<&Path>),
    repo: &Path,
    sink: &Sink,
    scope: (&[&str], &tokio::sync::watch::Receiver<Option<u8>>),
) -> Result<(NonZeroUsize, Host, PathBuf), ReadyError> {
    ready_among(args, roots, repo, sink, scope, args::FOUND).await
}

/// [`ready`] with the roots above the executable and in Claude Code's cache found by `found`.
async fn ready_among(
    args: &HostArgs,
    (given, saved): (Option<&Path>, Option<&Path>),
    repo: &Path,
    sink: &Sink,
    (tiers, stop): (&[&str], &tokio::sync::watch::Receiver<Option<u8>>),
    found: args::Finders<'_>,
) -> Result<(NonZeroUsize, Host, PathBuf), ReadyError> {
    let (concurrency, mut host) = concurrency_of(args)
        .and_then(|c| Ok((c, host_of(args)?)))
        .map_err(ReadyError::Refused)?;
    let mut known = Identity::default();
    let root = if args.delegate {
        if host.kind != HostKind::OpenCode || !sink.json() {
            return Err(ReadyError::Refused(
                "--delegate is opencode's alone, with --events json".into(),
            ));
        }
        let root = root_among(given, saved, None, found).map_err(ReadyError::Refused)?;
        host.agents =
            Some(opencode::delegated(args.agents.as_deref()).map_err(ReadyError::Refused)?);
        host.delegate = Some(delegate::Delegate::wired(sink, || std::io::stdin().lock()));
        root
    } else if host.kind == HostKind::OpenCode {
        let mut stop_rx = stop.clone();
        let version = tokio::select! {
            biased;
            code = wait_stop(&mut stop_rx) => return Err(ReadyError::Signalled(code)),
            res = opencode::version_of(&host.command, repo) => res.map_err(ReadyError::Refused)?,
        };
        let root =
            root_among(given, saved, Some(&|l| sink.log(l)), found).map_err(ReadyError::Refused)?;
        let ready =
            opencode::preflight(&host.command, &version, repo, &root, &|l| sink.log(l), stop)
                .await?;
        host.agents = reads::readable(ready.agents, &ready.reads, &root, &|l| sink.log(l));
        host.opencode_server = ready.server;
        known = Identity::known(Some(ready.version));
        root
    } else {
        root_among(given, saved, None, found).map_err(ReadyError::Refused)?
    };
    if host.kind == HostKind::Agy
        && let Some(anchor) = args::bare_model_spec(args)
    {
        agy::resolve_tiers(&mut host, &anchor, repo, tiers, Some(stop)).await;
    }
    if let Some(code) = *stop.borrow() {
        host.shutdown_server().await;
        return Err(ReadyError::Signalled(code));
    }
    host.identity = known;
    // Said once the host is ready, so a refusal before it stays the stream's one event.
    sink.log(&format!("craft plugin root: {}", root.display()));
    if !host.derived_models.is_empty() {
        sink.log(&agy::tiers_summary(&host.models, tiers));
    }
    Ok((concurrency, host, root))
}

/// Why a start or resume is refused on pinned MCP memory, if it is.
fn pinned_refusal(host: &Host, repo: &Path, here: &Path, args: &RunArgs) -> Option<String> {
    let gave = args.start.no_recall || args.start.prior_decisions.is_some();
    match args.run.as_deref() {
        None => pinned::refusal_in(host, repo, gave),
        Some(dir) => pinned::resumed::resume_refusal_in(host, here, pinned::resumed::review(dir)),
    }
}

fn stopping() -> tokio::sync::watch::Receiver<Option<u8>> {
    // Before any task starts, so no stopping signal finds craft without a handler while a task's
    // process group is up: the round in flight stops its tasks; the lifecycle chooses its ending
    // and recording policy (realm @nick/craft, nodes #40, #616).
    let signal = crate::review::stop_signal();
    let (stopping, stop) = tokio::sync::watch::channel(None);
    tokio::spawn(async move {
        if let Some(code) = signal.await {
            let _gone = stopping.send(Some(code));
        }
    });
    stop
}

pub async fn run(mut args: RunArgs) -> Result<ExitCode> {
    // Under --delegate stdin is the caller's reply channel, held open: a read to its end never returns.
    let shares_stdin = args.host.delegate
        && args
            .start
            .prior_decisions
            .as_deref()
            .is_some_and(|p| p.as_os_str() == "-");
    // Before the stop handler: a signal then ends an input held open, which no handler could
    // interrupt (realm @nick/craft, node #737).
    if args.run.is_none() && !shares_stdin {
        args.start.prior_decisions_read = crate::steps::prior_decisions(&args.start);
    }
    let stop = stopping();
    let sink = Sink::new(args.host.events == Some(EventFormat::Json)).monitoring(
        "review",
        args.host.backend,
        &args.start.cwd,
        args.run.as_deref().or(args.start.run_dir.as_deref()),
    );
    if shares_stdin {
        return refused(
            &sink,
            "--delegate cannot share stdin with --prior-decisions (-)",
        );
    }
    if let Some(why) = resume_refused(&args) {
        return refused(&sink, &why);
    }
    if args.start.prior_decisions.is_some()
        && let Some(Err(why)) = args
            .start
            .prior_decisions_read
            .as_ref()
            .map(crate::steps::check_prior_decisions)
    {
        return refused(&sink, &why);
    }
    let repo = std::path::absolute(&args.start.cwd)?;
    // A resume runs in the plugin root its start saved, unless given another (realm @nick/craft,
    // node #855).
    let saved = rerun::review_root(args.run.as_deref());
    let given = args.start.craft_root.as_deref();
    let (concurrency, host, root) = match ready(
        &args.host,
        (given, saved.as_deref()),
        &repo,
        &sink,
        (&models::TIERS, &stop),
    )
    .await
    {
        Ok(s) => s,
        Err(ReadyError::Refused(why)) => return refused(&sink, &why),
        Err(ReadyError::Signalled(code)) => return stopped_before_start(&sink, code),
    };
    // A signal that arrived during or right after readiness stops the run before anything runs or
    // publishes (including `--run <dir> --comment`).
    if let Some(code) = *stop.borrow() {
        host.shutdown_server().await;
        return stopped_before_start(&sink, code);
    }
    // The tasks start in the repository the run reviews: on a resume, the one it recorded
    // (drive.rs), wherever the resume is started from; a start roots its host binary itself.
    let here = rerun::review_repo(args.run.as_deref()).unwrap_or_else(|| repo.clone());
    if let Some(why) = pinned_refusal(&host, &repo, &here, &args) {
        host.shutdown_server().await;
        return refused(&sink, &why);
    }
    let told = rerun::given(&args.host);
    let rerun = told.clone().rooted(&here);
    let comment = args.start.comment;
    let preflight = !args.host.no_preflight;
    let saved = (saved.as_deref(), given.is_some());
    let mut start = args.start;
    start
        .record
        .get_or_insert_with(|| env!("CARGO_PKG_VERSION").to_owned());
    start.craft_root = Some(root.clone());
    start.driven = Some(told.clone());
    start.runtime = args
        .host
        .backend
        .to_possible_value()
        .map(|v| v.get_name().to_owned());
    start.models = host.named_models();
    let proto = InProcess {
        start,
        record_root: root.clone(),
        told: rerun::told(args.run.is_some(), comment, (&rerun, &root), saved, &sink),
    };
    drive_review(
        &sink,
        &proto,
        (&host, &root, &repo, &here),
        (concurrency, preflight, comment),
        (args.run.as_deref(), &told, &stop),
    )
    .await
}

async fn drive_review(
    sink: &Sink,
    proto: &InProcess<'_>,
    (host, root, repo, here): (&Host, &Path, &Path, &Path),
    (concurrency, preflight, comment): (NonZeroUsize, bool, bool),
    (resume, told, stop): (
        Option<&Path>,
        &craft_step::stop::Driven,
        &tokio::sync::watch::Receiver<Option<u8>>,
    ),
) -> Result<ExitCode> {
    let log = |line: &str| sink.log(line);
    let emit = |event: Event| sink.emit(event);
    log(&format!(
        "review {} in {}: {} over {}, up to {concurrency} task(s) at once",
        env!("CARGO_PKG_VERSION"),
        host.name(),
        host.command.display(),
        repo.display()
    ));
    let again = |run: &str| rerun::again(told, run, here);
    let driver = Driver {
        proto,
        round: RoundCtx {
            host,
            root,
            repo,
            concurrency,
            deadline: None,
            backoff: None,
            preflight,
            log: &log,
            emit: &emit,
            stop: stop.clone(),
        },
        again: &again,
    };
    let (answer, code) = ending::drive(&driver, resume, comment).await;
    host.shutdown_server().await;
    ended(
        sink,
        &answer.text,
        Event::result(answer.step.as_ref(), answer.run, (answer.finished, code))
            .saying_next(answer.says_next),
        code,
    )
}

/// A run command's exit: the stopping signal's, when one stopped it; [`BUSY_EXIT`] when another
/// process held the run so its step never ran, as a step command exits for its caller to try
/// again; else 1 for a run not finished whole, 0 for one that was.
pub(crate) fn exit_of(stopped: Option<u8>, answer: &ending::Answer, busy: bool) -> u8 {
    stopped.unwrap_or(if busy {
        BUSY_EXIT
    } else {
        u8::from(!answer.finished)
    })
}
