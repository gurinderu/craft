//! Read-only terminal monitoring (realm @nick/craft, nodes #818–#822).

mod attempt;
mod history;
mod nodes;
mod reader;
#[cfg(test)]
mod tests;
mod watch;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result, bail};
use craft_tui::dashboard::{self, Browser, Mode};

#[derive(Debug, Clone, clap::Args)]
pub struct Selection {
    /// Only runs in this repository (path or a substring of its recorded path).
    #[arg(long)]
    pub project: Option<String>,
    /// Only currently running or unconfirmed executions.
    #[arg(long, conflicts_with = "history")]
    pub active: bool,
    /// Only finished or interrupted runs.
    #[arg(long, conflicts_with = "active")]
    pub history: bool,
    /// Maximum historical runs; current runs are never dropped by this limit.
    #[arg(long, default_value = "100", value_parser = clap::value_parser!(u32).range(1..=10000))]
    pub limit: u32,
    /// Skip this many historical runs, newest first.
    #[arg(long, default_value = "0")]
    pub offset: usize,
}

impl Selection {
    fn mode(&self, default: Mode) -> Mode {
        if self.active {
            Mode::Active
        } else if self.history {
            Mode::History
        } else {
            default
        }
    }
}

#[derive(Debug, clap::Args)]
pub struct TreeArgs {
    #[command(flatten)]
    pub selection: Selection,
    /// Refresh the textual tree in place; q or Ctrl-C closes only this viewer.
    #[arg(long)]
    pub watch: bool,
}

#[derive(Debug, clap::Args)]
pub struct TuiArgs {
    /// The run store; ~/.craft/runs when absent.
    #[arg(long)]
    pub store: Option<PathBuf>,
    #[command(flatten)]
    pub selection: Selection,
}

pub fn tui(args: &TuiArgs) -> Result<ExitCode> {
    let store = args
        .store
        .clone()
        .or_else(craft_store::read::home_store)
        .context("no home for the run store; pass --store")?;
    let mut reader = reader::Reader::new(store, args.selection.clone());
    dashboard::run(
        |page| {
            reader
                .page(page)
                .map(|v| v.overview())
                .map_err(std::io::Error::other)
        },
        args.selection.mode(Mode::Active),
    )?;
    Ok(ExitCode::SUCCESS)
}

pub fn tree(args: &TreeArgs, store: &Path, json: bool) -> Result<ExitCode> {
    if args.watch && json {
        bail!("--watch and --json cannot be combined; omit --watch for NDJSON");
    }
    let mut reader = reader::Reader::new(store.to_path_buf(), args.selection.clone());
    let mode = args.selection.mode(Mode::All);
    if args.watch {
        watch::run(&mut reader, mode)?;
        return Ok(ExitCode::SUCCESS);
    }
    let data = reader.load()?;
    let mut out = std::io::stdout().lock();
    if json {
        for run in data.runs.iter().filter(|r| r.keeps(mode)) {
            // Serialized first: a broken pipe then reaches `runs` as the io::Error it ends quietly on,
            // not wrapped in serde_json's error.
            writeln!(out, "{}", crate::printed::json(run)?)?;
        }
    } else {
        let mut browser = Browser::new(mode);
        browser.refresh(data.overview());
        write!(out, "{}", dashboard::plain(&browser))?;
        writeln!(out, "{}", dashboard::safe_text(&data.note))?;
    }
    for warning in &data.warnings {
        writeln!(
            std::io::stderr().lock(),
            "craft runs tree: {}",
            craft_review::plain::escaped_line(warning)
        )?;
    }
    Ok(ExitCode::SUCCESS)
}
