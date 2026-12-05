//! The degraded notes of a round its host ended without a submit — a stopping signal cut it short,
//! or no account was logged in — kept in the run's directory as its answer files are, so the next
//! submit, a resume's too, takes them beside the answers that landed and the run never reads as a
//! full one (realm @nick/craft, node #752). Nothing is submitted after a stop: the host only writes
//! the file, and the kind reads it. A host that holds no lock on the run sets its notes aside in a
//! file of its own instead ([`set_aside`]), which no step holding the run can drop.

use std::fmt::Display;
use std::path::{Path, PathBuf};

use crate::handoff::HandoffError;
use crate::{aside, take};

/// What names the notes a host sets aside ([`set_aside`]).
pub(crate) const STEM: &str = "host-degraded";

/// The step's one snapshot of the notes and observations set aside in the run in `dir`
/// (`crate::aside`): the step that holds the run's lock calls it once as it begins, before it
/// reads them; one set aside after it waits for the next step.
pub fn snapshot(dir: &Path) {
    aside::snapshot(dir);
}

/// Sets `notes` aside in a file of its own, for a host holding no lock on the run
/// (`crate::aside`): each once, whole or not at all; the path it wrote, `None` when there is no
/// note.
///
/// # Errors
/// When the file cannot be written.
pub fn set_aside(dir: &Path, notes: &[String]) -> Result<Option<PathBuf>, HandoffError> {
    let mut kept = Vec::new();
    take::note(&mut kept, notes);
    if kept.is_empty() {
        return Ok(None);
    }
    aside::write(dir, STEM, &kept).map(Some)
}

/// `<run>/host-degraded.json`: the notes kept for the next submit, as a JSON array of strings.
#[must_use]
pub fn file(dir: &Path) -> PathBuf {
    dir.join("host-degraded.json")
}

/// Keeps `notes` for the run's next submit beside any kept already, each once; nothing is written
/// when none is new.
///
/// # Errors
/// When the file cannot be written.
pub fn keep(dir: &Path, notes: &[String]) -> Result<(), HandoffError> {
    replace(dir, notes, &[]).map(drop)
}

/// Keeps `notes` in place of each of `replaced` the run holds, and returns what it holds then: a
/// host that keeps a round's notes as they arise (the Claude Code driver, realm @nick/craft, node
/// #762) says a note again as more of the round's tasks fall back, and the note it kept before
/// goes. Nothing is written when the notes do not change; the file goes when none is left.
///
/// # Errors
/// When the file cannot be written.
pub fn replace(
    dir: &Path,
    notes: &[String],
    replaced: &[String],
) -> Result<Vec<String>, HandoffError> {
    let before = held(dir);
    let mut all: Vec<String> = before
        .iter()
        .filter(|n| !replaced.iter().any(|r| r.trim() == n.as_str()))
        .cloned()
        .collect();
    take::note(&mut all, notes);
    if all == before {
        return Ok(all);
    }
    if all.is_empty() {
        return std::fs::remove_file(file(dir))
            .map(|()| all)
            .map_err(|source| HandoffError::Unwritable {
                path: file(dir),
                source,
            });
    }
    let text = format!("{}\n", serde_json::to_string_pretty(&all)?);
    let (path, tmp) = (file(dir), dir.join("host-degraded.json.tmp"));
    std::fs::write(&tmp, text).map_err(|source| HandoffError::Unwritable {
        path: tmp.clone(),
        source,
    })?;
    std::fs::rename(&tmp, &path).map_err(|source| HandoffError::Unwritable { path, source })?;
    Ok(all)
}

/// The notes kept for the next submit, each once: the file's, then those set aside, each taken —
/// so [`forget`] removes it once a saved state holds them —; none without them, and one saying so
/// for a file that cannot be read, so it still marks the run as weaker than asked. The step that
/// takes them holds the run's lock.
#[must_use]
pub fn kept(dir: &Path) -> Vec<String> {
    let mut all = held(dir);
    for taken in aside::taken(dir, STEM) {
        take::note(&mut all, &read(&taken));
    }
    // Observations set aside that no driver's submit took — a run its native driver resumed —
    // still say the round ran weaker.
    take::note(&mut all, &crate::claude::aside_notes(dir));
    all
}

/// Where notes a host kept for the run in `dir` wait, if any: its file, or one set aside — notes,
/// or observations that give them (`crate::claude::observed::set_aside`).
#[must_use]
pub fn left(dir: &Path) -> Option<PathBuf> {
    Some(file(dir))
        .filter(|f| f.exists())
        .or_else(|| aside::left(dir, STEM))
        .or_else(|| aside::left(dir, crate::claude::observed::STEM))
}

/// The notes the file holds, as [`kept`] reads them.
fn held(dir: &Path) -> Vec<String> {
    read(&file(dir))
}

/// The notes `path` holds: none without it, one saying so when it cannot be read.
fn read(path: &Path) -> Vec<String> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Vec::new(),
        Err(e) => return vec![unread(path, e)],
    };
    serde_json::from_str(&text).unwrap_or_else(|e| vec![unread(path, e)])
}

/// Forgets the kept notes once a saved state holds them — the file's and those [`kept`] took; one
/// set aside since keeps waiting. A file left behind is only taken once more, each of its notes
/// kept once.
pub fn forget(dir: &Path) {
    let _gone = std::fs::remove_file(file(dir));
    aside::forget(dir, STEM);
    crate::claude::observed::forget_taken(dir);
}

fn unread(path: &Path, why: impl Display) -> String {
    format!(
        "the degraded notes the host kept in {} could not be read ({why}): part of this run may have run weaker than it reads.",
        path.display()
    )
}

#[cfg(test)]
mod tests;
