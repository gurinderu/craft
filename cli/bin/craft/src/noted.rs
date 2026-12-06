//! `craft review | triage | audit note`: a round's degraded notes kept in its run as they arise
//! (`craft_step::noted`, realm @nick/craft, nodes #752, #762), for a host that keeps them in no
//! process of its own — the Claude Code driver, whose sandbox writes no file: the next submit, a
//! resume's too, takes them, so a round cut before its submit still reads as weaker than asked.
//! With `--aside` the round's are set aside with no lock on the run — its submit found another
//! process holding it — for the next step that takes them (`craft_step::claude::set_aside`).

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
    /// What the Claude Code driver saw of the round's tasks so far, as one JSON object
    /// (`craft_step::claude::observed`): the notes they give are kept in place of the ones the
    /// run's earlier observations gave.
    #[arg(long)]
    pub observed: Option<String>,
    /// Set the round's observations and notes aside, each in a file of its own, without the run's
    /// lock: its submit found another process holding the run. Printed: `{run, aside}`, the files.
    #[arg(long, conflicts_with = "replaces")]
    pub aside: bool,
}

/// Keeps the notes in the run and prints what it holds then: `{run, kept}`. A directory with no
/// run's state, or a run whose state says it is done, is refused: a note is kept only for a round still to be submitted.
///
/// # Errors
/// When the directory holds no run, the run is done, or the notes cannot be written.
pub fn note(a: &NoteArgs) -> Result<ExitCode> {
    print(&noted(a)?)
}

/// What [`note`] prints, the notes kept.
fn noted(a: &NoteArgs) -> Result<serde_json::Value> {
    let run =
        std::path::absolute(&a.run).with_context(|| format!("resolving {}", a.run.display()))?;
    let state = run.join("state.json");
    if !state.is_file() {
        bail!(
            "{} holds no run (no state.json): no note was kept",
            run.display()
        );
    }
    let done = || bail!("the run in {} is done: no note was kept", run.display());
    if finished(&state) {
        return done();
    }
    if a.aside {
        let wrote = craft_step::claude::set_aside(&run, a.observed.as_deref(), &a.degraded)
            .with_context(|| format!("setting the round's notes aside in {}", run.display()))?;
        let wrote: Vec<String> = wrote.iter().map(|p| p.display().to_string()).collect();
        return Ok(json!({"run": run.display().to_string(), "aside": wrote}));
    }
    let held = craft_step::claude::note_lock(&run)
        .with_context(|| format!("keeping the degraded notes in {}", run.display()))?;
    // The run's last submit may have finished it while this note waited.
    if finished(&state) {
        return done();
    }
    let kept =
        craft_step::claude::noting(&held, &run, a.observed.as_deref(), &a.degraded, &a.replaces)
            .with_context(|| format!("keeping the degraded notes in {}", run.display()))?;
    Ok(json!({"run": run.display().to_string(), "kept": kept}))
}

/// Whether the run's state says it is done: every kind keeps its phase in `state.json` and names
/// the last one `done`. A state that cannot be read is not judged here; its submit says why.
fn finished(state: &std::path::Path) -> bool {
    std::fs::read_to_string(state)
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .is_some_and(|v| v.get("phase").and_then(serde_json::Value::as_str) == Some("done"))
}

#[cfg(test)]
mod tests;
