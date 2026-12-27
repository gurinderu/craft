//! `craft audit start | submit | status | note`: the audit of a whole project on the step protocol
//! (`craft_audit::step`; realm @nick/craft, node #588), each step printed as one JSON line; a run
//! started with `--record` files its record in the run store itself when a pass ends. Its start
//! runs the mechanical gate once over the whole scope, as `craft review start` runs it over a
//! change, unless `--no-gate`, and reads the code graph for its dimensions beside it, unless
//! `--no-dimensions`.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result};
use clap::Subcommand;
use craft_audit::state::{Args, Recording};
use craft_audit::step::{self, StartOptions};

use crate::filing_worker::BoundedWriter;
use crate::steps::{default_run_dir, filing_root, given_answers, print, session};

mod args;

pub use args::{StartArgs, StartCommand, StatusArgs, SubmitArgs};

#[derive(Subcommand)]
pub enum AuditCommand {
    /// Run the whole audit with a host's read-only agents and print its verdict and report path.
    Run(Box<crate::run::audit::RunArgs>),
    /// Open an audit: list the project's tracked files and print the lens agents its first pass
    /// buys.
    Start(StartCommand),
    /// Hand in the answers to an audit's pending tasks and print what comes next; `--resume` on a
    /// finished audit reads the files it left unread.
    Submit(crate::engine_args::Resumed<SubmitArgs>),
    /// Print where an audit stands.
    Status(StatusArgs),
    /// Keep a round's degraded notes in the run as they arise, for its next submit to take.
    Note(crate::noted::NoteArgs),
    /// File the INCOMPLETE record of a run the binary never finished, for a driver that runs no
    /// process of its own.
    Unfinished(crate::unfinished::UnfinishedArgs),
    /// Print how a run ended whose step the driver lost, as its status says it, filing what that
    /// ending files.
    Recover(crate::recover::AuditRecoverArgs),
}

pub async fn audit(cmd: AuditCommand) -> Result<ExitCode> {
    match cmd {
        AuditCommand::Run(a) => crate::run::audit::run(*a).await,
        AuditCommand::Start(mut a) => {
            let given = a.engine_args.is_some();
            let taken = crate::engine_args::audit_start(&mut a)?;
            crate::engine_args::judged("audit", given, taken, || {
                let step = step::start(&options(&a.start)?, &BoundedWriter)?;
                print(&crate::observed::planned(step, true, Vec::new()))
            })
        }
        AuditCommand::Submit(a) => {
            let taken = crate::engine_args::audit_resume(&a)?;
            crate::engine_args::judged("audit", a.engine_args.is_some(), taken, || {
                print(&submit_observed(&a.submit)?)
            })
        }
        AuditCommand::Status(a) => print(&status(&a.run)?),
        AuditCommand::Note(a) => crate::noted::note(&a),
        AuditCommand::Recover(a) => crate::recover::audit(&a),
        AuditCommand::Unfinished(a) => {
            crate::unfinished::unfinished(crate::unfinished::Kind::Audit, &a)
        }
    }
}

pub(crate) fn status(run: &Path) -> Result<serde_json::Value> {
    Ok(step::status(&absolute(run)?)?)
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
fn submit_observed(a: &SubmitArgs) -> Result<serde_json::Value> {
    let run = absolute(&a.run)?;
    crate::observed::submit(&run, "audit", a.observed.as_deref(), a.resume, |late| {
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
    // Only a root this invocation names; with none the run keeps the one it saved.
    let root = a.craft_root.as_deref().and_then(|r| craft_root(Some(r)));
    let said = step::Said {
        degraded: &a.degraded,
        limit: a.limit.as_deref(),
        resume: a.resume,
        abandoned,
        craft_root: root.as_deref(),
        host_errors: &a.host_errors,
    };
    let run = absolute(&a.run)?;
    let at = (crate::unfinished::Kind::Audit, run.as_path(), a.resume);
    crate::unfinished::stop::stepped_on(at, &BoundedWriter, || {
        Ok(step::submit_told(
            &run,
            given.as_ref(),
            &said,
            told,
            &BoundedWriter,
        )?)
    })
}

/// `p` made absolute, so the files a step names are found from wherever its agents run.
fn absolute(p: &Path) -> Result<PathBuf> {
    std::path::absolute(p).with_context(|| format!("resolving {}", p.display()))
}

/// The craft plugin root the prompts name the skills under: the one given, else the one above
/// this binary.
fn craft_root(given: Option<&Path>) -> Option<String> {
    let root = given
        .map(Path::to_path_buf)
        .or_else(crate::review::find_craft_root)?;
    Some(match craft_review::prompts::craft_root_near(&root) {
        Some((found, _)) => found,
        None => root.display().to_string(),
    })
}

/// Where the dimensions find the code graph, as a review finds it for its consumers list: the
/// reviewer's profiles, then `CRAFT_CODE_GRAPH` or `codebase-memory-mcp` on PATH (set empty, none).
fn dimension_setup() -> craft_audit::dimensions::DimensionSetup {
    craft_audit::dimensions::DimensionSetup {
        projects: crate::init::projects_dir(),
        probe: crate::init::sources_setup().map_or_else(String::new, |s| s.code_graph),
        cancel: craft_review::cancel::Cancel::default(),
    }
}

pub(crate) fn options(a: &StartArgs) -> Result<StartOptions> {
    let run_dir = match &a.run_dir {
        Some(d) => d.clone(),
        None => default_run_dir()?,
    };
    let prior_decisions = if let Some(v) = &a.prior_decisions_value {
        Some(Ok(v.clone()))
    } else if let Some(p) = a.prior_decisions.as_deref() {
        let read = crate::steps::json_input(p).map_err(|e| format!("{e:#}"));
        crate::steps::check_prior_decisions(&read).map_err(craft_audit::AuditError::Refused)?;
        Some(read)
    } else {
        None
    };
    let args = Args {
        paths: a.path.clone(),
        batch_bytes: a.batch_bytes.get(),
        lens_agents: a.lens_agents.map(std::num::NonZeroUsize::get),
        craft_version: a
            .record
            .clone()
            .unwrap_or_else(|| env!("CARGO_PKG_VERSION").into()),
        craft_root: craft_root(a.craft_root.as_deref()),
        record: a.record.as_ref().map(|_| Recording {
            root: filing_root(a.record_root.as_deref()).unwrap_or_default(),
            session: session(),
            id: String::new(),
        }),
        runtime: None,
        driven: None,
        prior_decisions,
        no_recall: a.no_recall,
        recall_degraded: a.recall_degraded.clone(),
    };
    Ok(StartOptions {
        cwd: a.cwd.clone(),
        run_dir: absolute(&run_dir)?,
        args,
        gate: (!a.no_gate).then(|| craft_review::gate::GateSetup {
            budget: std::time::Duration::from_secs(a.gate_budget.get()),
            projects: crate::init::projects_dir(),
            ..craft_review::gate::GateSetup::default()
        }),
        dimensions: (!a.no_dimensions).then(dimension_setup),
    })
}
