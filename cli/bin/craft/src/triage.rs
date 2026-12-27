//! `craft triage start | submit | status | note`: the triage of review findings on the step protocol
//! (`craft_triage::step`; realm @nick/craft, node #616), each step printed as one JSON line; a
//! run started with `--record` files its record in the run store itself when it ends.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result};
use clap::Subcommand;
use craft_triage::TriageError;
use craft_triage::run::{Args, Recording};
use craft_triage::step::{self, StartOptions};

use crate::filing_worker::BoundedWriter;
use crate::steps::{default_run_dir, filing_root, given_answers, json_input, print, session};

mod args;

pub use args::{StartArgs, StartCommand, StatusArgs, SubmitArgs};

#[derive(Subcommand)]
pub enum TriageCommand {
    /// Run the whole triage with a host's read-only agents and print its plan path and summary.
    Run(Box<crate::run::triage::RunArgs>),
    /// Open a triage: print the gatherers of the sources named.
    Start(StartCommand),
    /// Hand in the answers to a triage's pending tasks and print what comes next.
    Submit(crate::engine_args::Resumed<SubmitArgs>),
    /// Print where a triage stands.
    Status(StatusArgs),
    /// Keep a round's degraded notes in the run as they arise, for its next submit to take.
    Note(crate::noted::NoteArgs),
    /// File the INCOMPLETE record of a run the binary never finished, for a driver that runs no
    /// process of its own.
    Unfinished(crate::unfinished::UnfinishedArgs),
    /// Print how a run ended whose step the driver lost, as its status says it, filing what that
    /// ending files.
    Recover(crate::recover::RecoverArgs),
}

pub async fn triage(cmd: TriageCommand) -> Result<ExitCode> {
    match cmd {
        TriageCommand::Run(a) => crate::run::triage::run(*a).await,
        TriageCommand::Start(mut a) => {
            let given = a.engine_args.is_some();
            let taken = crate::engine_args::triage_start(&mut a)?;
            crate::engine_args::judged("triage", given, taken, || {
                print(&crate::observed::planned(
                    start(&a.start)?,
                    true,
                    Vec::new(),
                ))
            })
        }
        TriageCommand::Submit(a) => {
            let taken = crate::engine_args::triage_resume(&a)?;
            crate::engine_args::judged("triage", a.engine_args.is_some(), taken, || {
                print(&submit_observed(&a.submit)?)
            })
        }
        TriageCommand::Status(a) => print(&status(&a.run)?),
        TriageCommand::Note(a) => crate::noted::note(&a),
        TriageCommand::Recover(a) => crate::recover::triage(&a),
        TriageCommand::Unfinished(a) => {
            crate::unfinished::unfinished(crate::unfinished::Kind::Triage, &a)
        }
    }
}

pub(crate) fn submit(a: &SubmitArgs) -> Result<serde_json::Value> {
    submit_abandoning(a, &a.abandoned, None)
}

/// [`submit`] of a resume `told` which command drives the run now, kept by the step that moves
/// it on (`craft_step::stop::Told`; realm @nick/craft, node #947).
pub(crate) fn submit_told(
    a: &SubmitArgs,
    told: Option<&craft_step::stop::Told>,
) -> Result<serde_json::Value> {
    submit_abandoning(a, &a.abandoned, told)
}

/// The submit the Claude Code driver runs: what it saw of the round taken first
/// ([`crate::observed`]), the next step's tasks planned.
pub(crate) fn submit_observed(a: &SubmitArgs) -> Result<serde_json::Value> {
    let run = absolute(&a.run)?;
    crate::observed::submit(&run, "triage", a.observed.as_deref(), a.resume, |late| {
        submit_abandoning(a, &[a.abandoned.as_slice(), late].concat(), None)
    })
}

/// [`submit_told`] with `abandoned` the tasks abandoned at their deadline.
fn submit_abandoning(
    a: &SubmitArgs,
    abandoned: &[String],
    told: Option<&craft_step::stop::Told>,
) -> Result<serde_json::Value> {
    let given = a.answers.as_deref().map(given_answers).transpose()?;
    let said = step::Said {
        degraded: &a.degraded,
        limit: a.limit.as_deref(),
        resume: a.resume,
        abandoned,
        host_errors: &a.host_errors,
    };
    let run = absolute(&a.run)?;
    let at = (crate::unfinished::Kind::Triage, run.as_path(), a.resume);
    crate::unfinished::stop::stepped_on(at, &BoundedWriter, || {
        Ok(step::submit_told(
            &run,
            given.as_ref(),
            &said,
            told,
            &BoundedWriter,
        )?)
    })
    // Worded again: the Workflow's answer says what filing the stop did (realm @nick/craft, node
    // #946).
    .map(step::with_answer)
}

pub(crate) fn status(run: &Path) -> Result<serde_json::Value> {
    Ok(step::status(&absolute(run)?)?)
}

/// `p` made absolute, so the files a step names are found from wherever its agents run.
fn absolute(p: &Path) -> Result<PathBuf> {
    std::path::absolute(p).with_context(|| format!("resolving {}", p.display()))
}

/// Refuses two inputs read from stdin: the second would read it empty.
fn one_stdin(a: &StartArgs) -> Result<()> {
    let stdin = |p: &Option<PathBuf>| p.as_deref().is_some_and(|p| p.as_os_str() == "-");
    if stdin(&a.prior_ledger) && stdin(&a.prior_decisions) {
        return Err(refused(
            "--prior-ledger and --prior-decisions cannot both be read from stdin (-)".into(),
        ));
    }
    Ok(())
}

/// An argument the triage refuses before any work, exiting as a refused argument does.
fn refused(why: String) -> anyhow::Error {
    TriageError::Refused(why).into()
}

/// The JSON text the engine's argument `key` gave.
fn inline_json(text: &str, key: &str) -> Result<serde_json::Value> {
    serde_json::from_str(text).with_context(|| format!("the engine's {key} is not JSON"))
}

fn start(a: &StartArgs) -> Result<serde_json::Value> {
    Ok(step::start(&options(a)?, &BoundedWriter)?)
}

pub(crate) fn options(a: &StartArgs) -> Result<StartOptions> {
    one_stdin(a)?;
    let run_dir = match &a.run_dir {
        Some(d) => d.clone(),
        None => default_run_dir()?,
    };
    let prior_ledger = match (&a.prior_ledger_text, &a.prior_ledger) {
        (Some(t), _) => inline_json(t, "priorLedger"),
        (None, Some(p)) => json_input(p),
        (None, None) => Ok(serde_json::Value::Array(Vec::new())),
    }
    .and_then(|v| serde_json::from_value(v).map_err(Into::into))
    .map_err(|e| refused(format!("the prior ledger is not a JSON list: {e:#}")))?;
    let prior_decisions = match (&a.prior_decisions_text, &a.prior_decisions) {
        (Some(t), _) => Some(inline_json(t, "priorDecisions").map_err(|e| format!("{e:#}"))),
        (None, Some(p)) => {
            let read = json_input(p).map_err(|e| format!("{e:#}"));
            crate::steps::check_prior_decisions(&read).map_err(refused)?;
            Some(read)
        }
        (None, None) => None,
    };
    let args = Args {
        report: a.report.clone(),
        pr: a.pr.clone(),
        base: a.base.clone(),
        pr_base: a.pr_base.clone(),
        repo: a.repo.clone(),
        prior_ledger,
        prior_decisions,
        no_recall: a.no_recall,
        recall_degraded: a.recall_degraded.clone(),
        craft_version: a
            .record
            .clone()
            .unwrap_or_else(|| env!("CARGO_PKG_VERSION").into()),
        record: a.record.as_ref().map(|_| Recording {
            root: filing_root(a.record_root.as_deref()).unwrap_or_default(),
            session: session(),
            id: String::new(),
        }),
        ..Args::default()
    };
    let run_dir = absolute(&run_dir)?;
    Ok(StartOptions {
        cwd: a.cwd.clone(),
        run_dir,
        args,
    })
}

#[cfg(test)]
mod tests;
