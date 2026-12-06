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

/// The notes kept for the next submit, each once: the file's, then those the step's snapshot
/// ([`snapshot`]) took of the ones set aside — [`forget`] removes each read once a saved state
/// holds them —; none without them, and one saying so for a file that cannot be read, so it still
/// marks the run as weaker than asked. A file set aside that cannot be read gets its set-aside name
/// back as the read fails, so it is never forgotten, and the next step takes it again. The step
/// that takes them holds the run's lock.
///
/// # Errors
/// When a file set aside that cannot be read cannot be given its set-aside name back
/// (`crate::aside::unread`): the step fails before it forgets any notes, and the next step reads it
/// again; on the Claude Code driver's submit, the observations that submit took are already kept
/// in the run's own file and its memo saved, and its retry takes them from there.
pub fn kept(dir: &Path) -> Result<Vec<String>, HandoffError> {
    let mut all = held(dir);
    for taken in aside::taken(dir, STEM) {
        let notes = match readable(&taken) {
            Ok(notes) => notes,
            Err(why) => vec![unread(&aside::unread(&taken)?, why)],
        };
        take::note(&mut all, &notes);
    }
    // Observations set aside that no driver's submit took — a run its native driver resumed —
    // still say the round ran weaker.
    take::note(&mut all, &crate::claude::aside_notes(dir)?);
    Ok(all)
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
    match readable(path) {
        Ok(notes) => notes,
        Err(Unread::Missing) => Vec::new(),
        Err(why) => vec![unread(path, why)],
    }
}

/// Why a notes file could not be read.
enum Unread {
    Missing,
    Io(std::io::Error),
    Json(serde_json::Error),
}

impl Display for Unread {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Missing => f.write_str("it is gone"),
            Self::Io(e) => e.fmt(f),
            Self::Json(e) => e.fmt(f),
        }
    }
}

/// The notes `path` holds, or why they cannot be read.
fn readable(path: &Path) -> Result<Vec<String>, Unread> {
    let text = std::fs::read_to_string(path).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            Unread::Missing
        } else {
            Unread::Io(e)
        }
    })?;
    serde_json::from_str(&text).map_err(Unread::Json)
}

/// Forgets the kept notes once a saved state holds them — the file's and those [`kept`] read of
/// the ones the step's snapshot took; one it could not read, and one set aside since, keep
/// waiting. A file left behind is only read once more, each of its notes kept once.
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
