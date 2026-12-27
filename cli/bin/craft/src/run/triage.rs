//! Triage's lifecycle adapter to the native host loop (realm @nick/craft, nodes #616, #610).
mod ending;
mod lifecycle;
mod prepare;

pub(crate) use lifecycle::Triage;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::Result;
use craft_review::cancel::Cancel;
use craft_step::claude::lock::Held;
use craft_triage::step::StartOptions;
use serde_json::Value;

use super::drive::Driver;
use super::events::{Event, Sink};
use super::protocol::{Protocol, Said, Seen, Stepped};
use super::round::RoundCtx;
use super::{EventFormat, HostArgs};

#[derive(Debug, clap::Args)]
pub(crate) struct RunArgs {
    #[command(flatten)]
    pub(crate) host: HostArgs,
    #[command(flatten)]
    pub(crate) start: crate::triage::StartArgs,
    /// Resume this run; source arguments belong to its start and cannot be replaced.
    #[arg(long, conflicts_with_all = ["run_dir", "report", "pr", "base", "pr_base", "prior_ledger", "prior_decisions", "no_recall", "recall_degraded"])]
    pub(crate) run: Option<PathBuf>,
    /// Craft's plugin root, found above the executable when absent.
    #[arg(long, env = "CRAFT_ROOT")]
    pub(crate) craft_root: Option<PathBuf>,
}

struct InProcess {
    start: Option<StartOptions>,
    /// What a resume tells the run, kept by the save that commits its step (realm @nick/craft,
    /// node #947).
    told: Option<craft_step::stop::Told>,
}

impl Protocol for InProcess {
    type Life = Triage;

    fn start(&self, _cancel: &Cancel, _: &dyn Fn()) -> Result<Value> {
        let start = self
            .start
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("no triage start"))?;
        Ok(craft_triage::step::start(
            start,
            &crate::filing_worker::BoundedWriter,
        )?)
    }

    fn submit(&self, run: &Path, said: &Said) -> Stepped<Value> {
        let w = &crate::filing_worker::BoundedWriter as &dyn craft_review::filing::Writer;
        let refile = (crate::unfinished::Kind::Triage, w);
        let told = self.told.as_ref().filter(|_| said.resume);
        super::lock::submitting(run, said.resume, refile, || {
            crate::triage::submit_told(
                &crate::triage::SubmitArgs {
                    run: run.to_owned(),
                    answers: None,
                    degraded: said.degraded.clone(),
                    limit: said.limit.clone(),
                    resume: said.resume,
                    abandoned: said.abandoned.clone(),
                    host_errors: said.host_errors.clone(),
                    observed: None,
                },
                told,
            )
        })
    }

    fn recover(&self, run: &Path, seen: &Seen<'_>, held: Option<Held>) -> Result<Value> {
        crate::recover::triage_ending(&seen.told(run), &crate::filing_worker::BoundedWriter, held)
    }

    fn comment(&self, _run: &Path) -> Result<Value> {
        anyhow::bail!("triage returns a plan for the main session; it publishes nothing")
    }

    fn unfinished(&self, run: &Path, not_run: &[&str]) -> Option<Vec<String>> {
        super::stop_filed::unfinished(crate::unfinished::Kind::Triage, run, not_run)
    }
}

/// A refusal before anything ran: its answer and the last event, exit 2.
fn refused(sink: &Sink, why: &anyhow::Error) -> Result<ExitCode> {
    super::ended(
        sink,
        &format!("Triage refused: {why:#}. Nothing ran."),
        Event::TriageResult {
            plan_file: None,
            summary: None,
            run: None,
            stopped: None,
            finished: false,
            says_next: false,
            exit_code: 2,
        },
        2,
    )
}

/// A stop signal received before the loop started: nothing ran, exit with the signal's code.
fn stopped_before_start(sink: &Sink, code: u8) -> Result<ExitCode> {
    super::ended(
        sink,
        &format!("Triage stopped: triage run was stopped by a signal (exit {code}). Nothing ran."),
        Event::TriageResult {
            plan_file: None,
            summary: None,
            run: None,
            stopped: None,
            finished: false,
            says_next: false,
            exit_code: code,
        },
        code,
    )
}

pub(crate) async fn run(args: RunArgs) -> Result<ExitCode> {
    // A resume runs in the repository its state names, not the caller's directory.
    let recorded = args
        .run
        .as_deref()
        .and_then(|dir| craft_triage::state::load(dir).ok())
        .map(|s| s.cwd);
    let repo = match &recorded {
        Some(cwd) => cwd.as_path(),
        None if args.start.repo.is_empty() => args.start.cwd.as_path(),
        None => Path::new(&args.start.repo),
    };
    let sink = Sink::new(args.host.events == Some(EventFormat::Json)).monitoring(
        "triage",
        args.host.backend,
        repo,
        args.run.as_deref().or(args.start.run_dir.as_deref()),
    );
    let preflight = !args.host.no_preflight;
    let opts = match prepare::start_options(args) {
        Ok(o) => o,
        Err(e) => return refused(&sink, &e),
    };
    // Registered after any stdin read (#735) and before `ready` can spawn an ephemeral server or
    // `agy models`.
    let stop = super::stopping();
    let p = match prepare::host(opts, &sink, &stop).await {
        Ok(p) => p,
        Err(super::ReadyError::Refused(why)) => return refused(&sink, &anyhow::Error::msg(why)),
        Err(super::ReadyError::Signalled(code)) => return stopped_before_start(&sink, code),
    };
    if let Some(code) = *stop.borrow() {
        p.host.shutdown_server().await;
        return stopped_before_start(&sink, code);
    }
    let again = |dir: &str| format!("`{}`", p.driven.command("triage", Path::new(dir)));
    let log = |line: &str| sink.log(line);
    let emit = |event: Event| sink.emit(event);
    let proto = InProcess {
        start: p.start,
        told: p.told,
    };
    let driver = Driver {
        proto: &proto,
        round: RoundCtx {
            host: &p.host,
            root: &p.root,
            repo: &p.repo,
            concurrency: p.concurrency,
            deadline: None,
            backoff: None,
            preflight,
            log: &log,
            emit: &emit,
            stop: stop.clone(),
        },
        again: &again,
    };
    let (answer, code) = super::ending::drive(&driver, p.resume.as_deref(), false).await;
    p.host.shutdown_server().await;
    let last = answer.step.as_ref();
    let text = |key| {
        last.and_then(|s| s.get(key))
            .and_then(Value::as_str)
            .map(str::to_owned)
    };
    super::ended(
        &sink,
        &answer.text,
        Event::TriageResult {
            plan_file: text("planFile"),
            summary: text("summary"),
            run: answer.run,
            stopped: last.and_then(|s| s.get("stopped")).cloned(),
            finished: answer.finished,
            says_next: answer.says_next,
            exit_code: code,
        },
        code,
    )
}

#[cfg(test)]
#[path = "triage_tests.rs"]
mod tests;
