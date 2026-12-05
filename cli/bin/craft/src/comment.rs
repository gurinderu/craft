//! `craft review comment`: a finished run's findings published on its branch's pull request after
//! the fact (realm @nick/craft, node #270) — sorted and posted as a run started with `--comment`
//! is when it finishes, its record told what came of it — printed as the run's finished step.

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

use anyhow::{Context, Result};
use craft_review::filing;
use craft_review::publish::{self, PostSetup};
use serde_json::Value;

use crate::steps::{filing_root, stamped};

/// `craft review comment` as the command line takes it: the publication's arguments, and the
/// review engine's when its driver hands them on.
#[derive(Debug, clap::Args)]
pub struct CommentCommand {
    #[command(flatten)]
    pub comment: CommentArgs,
    /// The review engine's arguments, a JSON object, as a file or `-` for stdin: the pull request
    /// taken from them, refused unless they ask to publish the run `--run` names (`run=` with
    /// `comment=true`).
    #[arg(long, value_name = "FILE", conflicts_with = "pr")]
    pub engine_args: Option<std::path::PathBuf>,
}

#[derive(Debug, clap::Args)]
pub struct CommentArgs {
    /// The directory of the finished run `start` printed.
    #[arg(long)]
    pub run: PathBuf,
    /// The pull request to post on, by number; without it the pull request the run's chain
    /// recorded (given at its start, or found for a detached HEAD), else the reviewed branch's.
    #[arg(long)]
    pub pr: Option<u64>,
    /// The craft plugin root the run's records are stamped with, for a run whose telemetry knows
    /// none, as `submit --record-root`.
    #[arg(long)]
    pub record_root: Option<PathBuf>,
    #[command(flatten)]
    pub paging: crate::paged::Paging,
}

/// The publication under the run's lock, as the native driver's holds it: a recovery run by hand
/// on the run marks its stop in the state this step saves (realm @nick/craft, node #841).
pub fn comment(args: &CommentArgs) -> Result<ExitCode> {
    let step = crate::run::locked(&args.run, || comment_step(args))?;
    crate::paged::print(&step, &args.paging)
}

/// The finished step `comment` prints, with what amending its record did.
pub(crate) fn comment_step(args: &CommentArgs) -> Result<Value> {
    let began = Instant::now();
    let run = std::path::absolute(&args.run)
        .with_context(|| format!("resolving {}", args.run.display()))?;
    filing::adopt(&run, filing_root(args.record_root.as_deref()).as_deref());
    let step = stamped(
        publish::comment(&run, args.pr, &PostSetup::default())?,
        began,
    );
    Ok(
        match filing::republished(&run, &step, &crate::filing_worker::BoundedWriter) {
            Some(filed) => filing::with_filing(step, filed),
            None => step,
        },
    )
}
