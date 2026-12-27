//! The audit's lifecycle adapter to the native host loop (realm @nick/craft, nodes #588, #592,
//! #616): `craft audit run` drives the audit's steps itself, as `craft triage run` does the
//! triage's, calling the same in-process start, submit and status as the step commands.
mod ending;
mod lifecycle;
mod outcome;
mod prepare;

pub(crate) use lifecycle::{Audit, refiles};

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::Result;
use craft_audit::step::StartOptions;
use craft_review::cancel::Cancel;
use craft_step::claude::lock::Held;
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
    pub(crate) start: crate::audit::StartArgs,
    /// Resume this audit: a stopped one goes on, a finished one reads what it left unread or
    /// unjudged; what it reads belongs to its start and cannot be replaced.
    #[arg(long, conflicts_with_all = ["run_dir", "path", "batch_bytes", "lens_agents", "record", "record_root", "no_gate", "gate_budget", "no_dimensions", "prior_decisions", "no_recall", "recall_degraded"])]
    pub(crate) run: Option<PathBuf>,
}

struct InProcess {
    start: Option<StartOptions>,
    /// What a resume tells the run, kept by the save that commits its step (realm @nick/craft,
    /// node #947).
    told: Option<craft_step::stop::Told>,
    /// The start named its run directory (`--run-dir`): a start the gate's cut left there is
    /// started again in another.
    run_dir_given: bool,
    /// The craft root this invocation runs, which a resumed audit binds its tasks against.
    craft_root: PathBuf,
}

/// A start a stop cut short during its gate, its words saying how to start again.
#[derive(Debug)]
struct StartAgain(String);

impl std::fmt::Display for StartAgain {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for StartAgain {}

impl InProcess {
    /// How to start again after a start a stop cut short during its gate, which left its run
    /// directory holding the cut run.
    fn again(&self, dir: &Path) -> String {
        if self.run_dir_given {
            format!(
                "with a `--run-dir` other than {}, which keeps the cut run",
                dir.display()
            )
        } else {
            ": this command again".to_owned()
        }
    }
}

impl Protocol for InProcess {
    type Life = Audit;

    fn start(&self, cancel: &Cancel, taken: &dyn Fn()) -> Result<Value> {
        let mut start = self
            .start
            .clone()
            .ok_or_else(|| anyhow::anyhow!("no audit start"))?;
        // A stop asked during the gate kills the tool running, as it does a review's.
        if let Some(gate) = start.gate.as_mut() {
            gate.cancel = cancel.clone();
        }
        // And one during the graph's read stops the question running.
        if let Some(d) = start.dimensions.as_mut() {
            d.cancel = cancel.clone();
        }
        let w = &crate::filing_worker::BoundedWriter;
        craft_audit::step::start_watched(&start, w, taken).map_err(|e| {
            // A cut gate left its run directory holding the cut run: say how to start again.
            if let craft_audit::AuditError::GateCut(dir) = &e {
                let how = self.again(dir);
                let sep = if how.starts_with(':') { "" } else { " " };
                return StartAgain(format!("{e}{sep}{how}")).into();
            }
            e.into()
        })
    }

    fn submit(&self, run: &Path, said: &Said) -> Stepped<Value> {
        let w = &crate::filing_worker::BoundedWriter as &dyn craft_review::filing::Writer;
        let refile = (crate::unfinished::Kind::Audit, w);
        let told = self.told.as_ref().filter(|_| said.resume);
        super::lock::submitting(run, said.resume, refile, || {
            crate::audit::submit_told(
                &crate::audit::SubmitArgs {
                    run: run.to_owned(),
                    answers: None,
                    degraded: said.degraded.clone(),
                    limit: said.limit.clone(),
                    resume: said.resume,
                    abandoned: said.abandoned.clone(),
                    host_errors: said.host_errors.clone(),
                    observed: None,
                    craft_root: Some(self.craft_root.clone()),
                },
                told,
            )
        })
    }

    fn recover(&self, run: &Path, seen: &Seen<'_>, held: Option<Held>) -> Result<Value> {
        crate::recover::audit_ending(
            &crate::recover::AuditRecoverArgs {
                lost: seen.told(run),
                craft_root: Some(self.craft_root.clone()),
            },
            &crate::filing_worker::BoundedWriter,
            held,
        )
    }

    fn comment(&self, _run: &Path) -> Result<Value> {
        anyhow::bail!("an audit leaves its report for the session; it publishes nothing")
    }

    fn unfinished(&self, run: &Path, not_run: &[&str]) -> Option<Vec<String>> {
        super::stop_filed::unfinished(crate::unfinished::Kind::Audit, run, not_run)
    }
}

/// The last event: the finished step's verdict and report when it established them, `finished` with
/// its work whole or not; its answer names no way to go on unless told ([`Event::saying_next`]).
fn result(step: Option<&Value>, run: Option<String>, (finished, exit_code): (bool, u8)) -> Event {
    let text = |key| {
        step.and_then(|s| s.get(key))
            .and_then(Value::as_str)
            .map(str::to_owned)
    };
    let field = |key| step.and_then(|s| s.get(key)).cloned();
    Event::AuditResult {
        verdict: text("verdict"),
        report: text("report"),
        unread: field("unread"),
        unjudged: step.and_then(|s| s.get("unjudged")).and_then(Value::as_u64),
        run,
        stopped: field("stopped"),
        finished,
        says_next: false,
        exit_code,
    }
}

/// A refusal before anything ran: its answer and the last event, exit 2.
fn refused(sink: &Sink, why: &anyhow::Error) -> Result<ExitCode> {
    super::ended(
        sink,
        &format!("Audit refused: {why:#}. Nothing ran."),
        result(None, None, (false, 2)),
        2,
    )
}

/// A stop signal received before the loop started: nothing ran, exit with the signal's code.
fn stopped_before_start(sink: &Sink, code: u8) -> Result<ExitCode> {
    super::ended(
        sink,
        &format!("Audit stopped: audit run was stopped by a signal (exit {code}). Nothing ran."),
        result(None, None, (false, code)),
        code,
    )
}

pub(crate) async fn run(args: RunArgs) -> Result<ExitCode> {
    // A resume runs in the audited repository its state names, not the caller's directory.
    let recorded = args
        .run
        .as_deref()
        .and_then(|dir| craft_audit::state::load(dir).ok())
        .map(|s| s.cwd);
    let sink = Sink::new(args.host.events == Some(EventFormat::Json)).monitoring(
        "audit",
        args.host.backend,
        recorded.as_deref().unwrap_or(&args.start.cwd),
        args.run.as_deref().or(args.start.run_dir.as_deref()),
    );
    let run_dir_given = args.start.run_dir.is_some();
    let preflight = !args.host.no_preflight;
    let opts = match prepare::start_options(args) {
        Ok(o) => o,
        Err(e) => return refused(&sink, &e),
    };
    // Registered after any stdin read (#737) and before `ready` can spawn an ephemeral server or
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
    let again = |dir: &str| format!("`{}`", p.driven.command("audit", Path::new(dir)));
    let log = |line: &str| sink.log(line);
    let emit = |event: Event| sink.emit(event);
    let proto = InProcess {
        start: p.start,
        told: p.told,
        run_dir_given,
        craft_root: p.root.clone(),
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
    // The audit ends as the review and the triage do: the last event joins the queue with the rest,
    // and the exit waits for what was offered (realm @nick/craft, node #690).
    super::ended(
        &sink,
        &answer.text,
        result(answer.step.as_ref(), answer.run, (answer.finished, code))
            .saying_next(answer.says_next),
        code,
    )
}

#[cfg(test)]
#[path = "audit_tests.rs"]
mod tests;
