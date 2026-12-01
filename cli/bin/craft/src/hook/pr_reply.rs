//! `craft hook pr-reply`'s entry: the hook input read, the check run over this machine's gh, git
//! and run store, its output printed and its line logged ([`super::role::reply`]).

use std::io::Read as _;
use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::Result;

use super::{ctx, role, said};

#[derive(Debug, clap::Args)]
pub struct PrReplyArgs {
    /// The run store to read; `~/.craft/runs`, where craft's record writer files, when absent.
    #[arg(long)]
    pub store: Option<PathBuf>,
    /// Run for the OpenCode plugin: its project agents count as role signs.
    #[arg(long)]
    pub opencode: bool,
}

/// `craft hook pr-reply`: before a shell command runs, refuse a publication to a pull request
/// whose head carries fix commits no craft:review run has read (realm @nick/craft, node #838;
/// [`role::reply`]). Its output printed, its line appended to the hook log; it always exits 0.
#[expect(
    clippy::unnecessary_wraps,
    reason = "every subcommand returns Result to main"
)]
pub fn pr_reply(args: &PrReplyArgs) -> Result<ExitCode> {
    let mut stdin = String::new();
    // No input reads as an empty one: no command, nothing to check.
    std::io::stdin()
        .read_to_string(&mut stdin)
        .unwrap_or_default();
    let ctx = ctx();
    let world = role::reply::local::Real {
        store: args
            .store
            .clone()
            .or_else(|| ctx.home.as_ref().map(|h| h.join(".craft/runs"))),
    };
    said(role::reply::run(&stdin, &ctx, &world, args.opencode), &ctx);
    Ok(ExitCode::SUCCESS)
}
