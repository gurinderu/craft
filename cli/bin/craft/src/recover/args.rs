//! What `craft <kind> recover` is told: the run, what only the driver saw of the step it lost, and
//! what a re-file of the run's record and its INCOMPLETE record carry.

use std::path::PathBuf;

/// What every kind's recovery is told.
#[derive(Debug, Clone, clap::Args)]
pub struct RecoverArgs {
    /// The run directory whose step the driver lost.
    #[arg(long)]
    pub run: PathBuf,
    /// The harness refused the lost step's command: the stop's cause, whatever the limit.
    #[arg(long)]
    pub harness: bool,
    /// The account's usage limit the driver saw, as it said it: the stop's cause, unless the
    /// harness refused the lost step; the pace's give-up on the request rate (`the provider kept
    /// refusing for its request rate…`) is its own cause, `rate`.
    #[arg(long)]
    pub limit: Option<String>,
    /// The output tokens the driver saw spent in its turn, for the records filed here.
    #[arg(long)]
    pub output_tokens: Option<u64>,
}

/// `craft review recover`.
#[derive(Debug, clap::Args)]
pub struct ReviewRecoverArgs {
    #[command(flatten)]
    pub lost: RecoverArgs,
    /// For the re-filed record's telemetry: the task agents the host has dispatched so far.
    #[arg(long)]
    pub agents: Option<u64>,
    /// What `--output-tokens` counts, as `submit` takes it.
    #[arg(long, value_parser = ["turn-delta"], requires = "output_tokens")]
    pub output_tokens_scope: Option<String>,
    /// Read the brief status, for a driver that could not copy the full one (realm @nick/craft,
    /// node #522): a run the binary ended is answered by its brief status (`unread`), not by the
    /// finished step it embeds.
    #[arg(long)]
    pub brief: bool,
    #[command(flatten)]
    pub paging: crate::paged::Paging,
    /// The craft plugin root a re-filed record is stamped with, as `submit --record-root` takes
    /// it: `craft review run`'s, which drives the run; none from the command line.
    #[arg(skip)]
    pub record_root: Option<PathBuf>,
}

/// `craft audit recover`.
#[derive(Debug, clap::Args)]
pub struct AuditRecoverArgs {
    #[command(flatten)]
    pub lost: RecoverArgs,
    /// The craft plugin directory a re-filing `--resume` binds the audit against, as `submit`
    /// takes it.
    #[arg(long, env = "CRAFT_ROOT")]
    pub craft_root: Option<PathBuf>,
}
