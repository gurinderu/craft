//! `craft review | triage | audit unfinished`: the INCOMPLETE record of a run the binary never
//! finished, filed by the binary for the Claude Code driver, whose sandbox runs no process of its
//! own (realm @nick/craft, nodes #551, #638). A run with a directory is filed from it: the review
//! into its segment's checkpoints, as `craft review run` files a run it stopped; a triage or an
//! audit as one record of that stop, keyed to the repository its state names. A run that never got
//! a directory — its start lost, or refused an argument — is keyed to `--cwd`.

use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::{Context, Result, bail};
use craft_review::filing::{StopCause, UNFINISHED, Writer};
use craft_step::unfinished::{INCOMPLETE, REFUSED, Unfinished, record};
use serde_json::Value;

use crate::filing_worker::BoundedWriter;
use crate::steps::print;

mod run;
mod send;

use send::{Sending, sent};

/// Which kind of run is filed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Review,
    Triage,
    Audit,
}

impl Kind {
    const fn engine(self) -> &'static str {
        match self {
            Self::Review => "review",
            Self::Triage => "triage-findings",
            Self::Audit => "audit",
        }
    }
}

/// Why the driver stopped the run, as the run store counts it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Cause {
    Start,
    Limit,
    Harness,
    Host,
    Step,
    Rounds,
}

impl From<Cause> for StopCause {
    fn from(c: Cause) -> Self {
        match c {
            Cause::Start => Self::Start,
            Cause::Limit => Self::Limit,
            Cause::Harness => Self::Harness,
            Cause::Host => Self::Host,
            Cause::Step => Self::Step,
            Cause::Rounds => Self::Rounds,
        }
    }
}

#[derive(Debug, clap::Args)]
#[command(group = clap::ArgGroup::new("why").required(true).args(["cause", "refused"]))]
pub struct UnfinishedArgs {
    /// The run's directory; absent for a run that never got one.
    #[arg(long)]
    pub run: Option<PathBuf>,
    /// The repository the record of a run with no directory is keyed to.
    #[arg(long, conflicts_with = "run", default_value = ".")]
    pub cwd: PathBuf,
    /// Why the driver stopped the run.
    #[arg(long, value_enum)]
    pub cause: Option<Cause>,
    /// The class of the argument the binary's start refused, nothing run.
    #[arg(long, conflicts_with = "run")]
    pub refused: Option<String>,
    /// The output tokens the driver saw spent in its turn, for the record.
    #[arg(long)]
    pub output_tokens: Option<u64>,
    /// The craft release the driver ran, for a run with no directory; this binary's when absent.
    #[arg(long, conflicts_with = "run")]
    pub craft_version: Option<String>,
    /// craft's plugin root the record's `craftCommit` is read off, for a run with no directory.
    #[arg(long, conflicts_with = "run")]
    pub record_root: Option<PathBuf>,
    /// The parent workflow that launched the run, for a run with no directory.
    #[arg(long, conflicts_with = "run")]
    pub via: Option<String>,
}

/// Files the record and prints what it did.
///
/// # Errors
/// When a run's directory holds no run's state, or its state cannot be read.
pub fn unfinished(kind: Kind, a: &UnfinishedArgs) -> Result<ExitCode> {
    print(&filed_by(kind, a, &BoundedWriter)?)
}

/// What [`unfinished`] prints, its record written through `w`.
fn filed_by(kind: Kind, a: &UnfinishedArgs, w: &dyn Writer) -> Result<Value> {
    let not_run: Vec<String> = match (a.cause, &a.refused) {
        (Some(c), _) => vec![UNFINISHED.to_owned(), StopCause::from(c).note().to_owned()],
        (None, Some(cls)) => vec![cls.clone()],
        (None, None) => bail!("say why the run is unfinished: --cause or --refused"),
    };
    match &a.run {
        Some(dir) => {
            let dir =
                std::path::absolute(dir).with_context(|| format!("resolving {}", dir.display()))?;
            run::filed(kind, &dir, &not_run, a.output_tokens, w)
        }
        None => runless(kind, a, &not_run, w),
    }
}

/// The record of a run that never got a directory, keyed to `--cwd`.
fn runless(kind: Kind, a: &UnfinishedArgs, not_run: &[String], w: &dyn Writer) -> Result<Value> {
    let repo =
        std::path::absolute(&a.cwd).with_context(|| format!("resolving {}", a.cwd.display()))?;
    let version = a
        .craft_version
        .clone()
        .unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_owned());
    let rec = record(&Unfinished {
        engine: kind.engine(),
        craft_version: &version,
        runtime: "claude-code",
        verdict: if a.refused.is_some() {
            REFUSED
        } else {
            INCOMPLETE
        },
        not_run,
        output_tokens: a.output_tokens,
        via: a.via.as_deref().filter(|v| !v.is_empty()),
        driver: (kind == Kind::Review).then_some("cli"),
    });
    let root = crate::steps::filing_root(a.record_root.as_deref()).unwrap_or_default();
    let at = Sending {
        run: &repo,
        repo: &repo,
        root: &root,
        session: &crate::steps::session(),
        identity: "",
        unless: "",
    };
    Ok(sent(&at, &rec, w))
}

#[cfg(test)]
mod tests;
