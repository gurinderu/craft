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
use clap::ValueEnum;
use craft_audit::step::StartOptions;
use craft_review::cancel::Cancel;
use serde_json::Value;

use super::drive::Driver;
use super::events::{Event, Sink};
use super::protocol::{Protocol, Said};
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
    /// The start named its run directory (`--run-dir`): a start the gate's cut left there is
    /// started again in another.
    run_dir_given: bool,
    /// The craft root this invocation runs, which a resumed audit binds its tasks against.
    craft_root: PathBuf,
}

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

    fn start(&self, cancel: &Cancel) -> Result<Value> {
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
        craft_audit::step::start(&start, &crate::filing_worker::BoundedWriter).map_err(|e| {
            // A cut gate left its run directory holding the cut run: say how to start again.
            if let craft_audit::AuditError::GateCut(dir) = &e {
                let how = self.again(dir);
                let sep = if how.starts_with(':') { "" } else { " " };
                return anyhow::anyhow!("{e}{sep}{how}");
            }
            e.into()
        })
    }

    fn submit(&self, run: &Path, said: &Said) -> Result<Value> {
        super::lock::submitting(run, said.resume, || {
            crate::audit::submit(&crate::audit::SubmitArgs {
                run: run.to_owned(),
                answers: None,
                degraded: said.degraded.clone(),
                limit: said.limit.clone(),
                resume: said.resume,
                abandoned: said.abandoned.clone(),
                observed: None,
                craft_root: Some(self.craft_root.clone()),
            })
        })
    }

    fn status(&self, run: &Path) -> Result<Value> {
        crate::audit::status(run)
    }

    fn comment(&self, _run: &Path) -> Result<Value> {
        anyhow::bail!("an audit leaves its report for the session; it publishes nothing")
    }

    fn unfinished(&self, _run: &Path, _not_run: &[&str]) -> Option<Vec<String>> {
        None
    }

    fn refiled(&self, run: &Path) -> super::refiled::Refiled {
        super::refiled::refiled(
            crate::unfinished::Kind::Audit,
            run,
            &crate::filing_worker::BoundedWriter,
        )
    }
}

/// The last event: the finished step's verdict and report when it established them.
fn result(step: Option<&Value>, run: Option<String>, exit_code: u8) -> Event {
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
        exit_code,
    }
}

/// A refusal before anything ran: its answer and the last event, exit 2.
fn refused(sink: &Sink, why: &anyhow::Error) -> Result<ExitCode> {
    super::ended(
        sink,
        &format!("Audit refused: {why:#}. Nothing ran."),
        result(None, None, 2),
        2,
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
    let p = match prepare::prepare(args, &sink) {
        Ok(p) => p,
        Err(e) => return refused(&sink, &e),
    };
    // No input is read from stdin before the loop: a signal finds the handler in place.
    let stop = super::stopping();
    let backend = p
        .host
        .kind
        .to_possible_value()
        .map(|v| v.get_name().to_owned())
        .unwrap_or_default();
    let again = |dir: &str| {
        format!(
            "`craft audit run --backend {backend} --run '{}'`",
            dir.replace('\'', r"'\''")
        )
    };
    let log = |line: &str| sink.log(line);
    let emit = |event: Event| sink.emit(event);
    let proto = InProcess {
        start: p.start,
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
            log: &log,
            emit: &emit,
            stop: stop.clone(),
        },
        again: &again,
    };
    let answer = super::ending::drive(&driver, p.resume.as_deref(), false).await;
    let code = (*stop.borrow()).unwrap_or(u8::from(!answer.finished));
    // The audit ends as the review and the triage do: the last event joins the queue with the rest,
    // and the exit waits for what was offered (realm @nick/craft, node #690).
    super::ended(
        &sink,
        &answer.text,
        result(answer.step.as_ref(), answer.run, code),
        code,
    )
}

#[cfg(test)]
#[test]
fn a_native_audit_submit_waits_for_the_run_s_lock() {
    super::locked_tests::waits_for_the_lock(|run| {
        let proto = InProcess {
            start: None,
            run_dir_given: false,
            craft_root: PathBuf::new(),
        };
        proto.submit(run, &Said::default()).is_ok()
    });
}

#[cfg(test)]
#[test]
fn a_native_audit_submit_refuses_a_run_a_recovery_marked_stopped() {
    let proto = InProcess {
        start: None,
        run_dir_given: false,
        craft_root: PathBuf::new(),
    };
    super::marked_tests::refuses_a_marked_run(super::marked_tests::audit, |run, said| {
        proto.submit(run, said)
    });
}

#[cfg(test)]
#[test]
fn a_native_audit_files_a_refused_run_s_stop_as_an_audit() {
    let proto = InProcess {
        start: None,
        run_dir_given: false,
        craft_root: PathBuf::new(),
    };
    super::marked_tests::refiles_as_its_kind(
        super::marked_tests::audit,
        |run| proto.refiled(run),
        "the run was started without --record: it files no record",
    );
}
