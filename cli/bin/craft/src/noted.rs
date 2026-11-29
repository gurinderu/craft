//! `craft review | triage | audit note`: a round's degraded notes kept in its run as they arise
//! (`craft_step::noted`, realm @nick/craft, nodes #752, #762), for a host that keeps them in no
//! process of its own — the Claude Code driver, whose sandbox writes no file: the next submit, a
//! resume's too, takes them, so a round cut before its submit still reads as weaker than asked.

use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::{Context, Result, bail};
use serde_json::json;

use crate::steps::print;

#[derive(Debug, clap::Args)]
pub struct NoteArgs {
    /// The run's directory.
    #[arg(long)]
    pub run: PathBuf,
    /// How the host ran this round's tasks weaker than asked, one note each.
    #[arg(long)]
    pub degraded: Vec<String>,
    /// A note this host kept before and now says otherwise: it goes from the run.
    #[arg(long)]
    pub replaces: Vec<String>,
}

/// Keeps the notes in the run and prints what it holds then: `{run, kept}`. A directory with no
/// run's state is refused, so a mistyped path keeps nothing a submit would never take.
///
/// # Errors
/// When the directory holds no run or the notes cannot be written.
pub fn note(a: &NoteArgs) -> Result<ExitCode> {
    let run =
        std::path::absolute(&a.run).with_context(|| format!("resolving {}", a.run.display()))?;
    if !run.join("state.json").is_file() {
        bail!(
            "{} holds no run (no state.json): no note was kept",
            run.display()
        );
    }
    let kept = craft_step::noted::replace(&run, &a.degraded, &a.replaces)
        .with_context(|| format!("keeping the degraded notes in {}", run.display()))?;
    print(&json!({"run": run.display().to_string(), "kept": kept}))
}
