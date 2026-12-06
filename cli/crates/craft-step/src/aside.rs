//! What a host that holds no lock on the run sets aside for its next step — a round's degraded notes
//! (the native driver) or its observations (the Claude Code driver), whose submit found another
//! process holding the run — each in a file of its own, `<stem>.aside-<nonce>.json`, written whole
//! or not at all. Nothing but its writer creates it and no step rewrites it, so no step that holds
//! the run can drop it: a step holding the run's lock takes one snapshot as it begins
//! ([`snapshot`]), renaming each to `<stem>.taken-<nonce>.json`, reads only the files taken, and
//! forgets only those once the run holds them. One set aside after that snapshot keeps its name,
//! and waits for the next step; one the step could not read gets its set-aside name back as the
//! read fails ([`unread`]), so the step's forget leaves it and the next snapshot takes it again.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

use crate::handoff::HandoffError;

/// What names a file set aside, after its stem.
const ASIDE: &str = ".aside-";
/// What names a file a step took and has not forgotten yet, after its stem.
const TAKEN: &str = ".taken-";
const JSON: &str = ".json";

/// Sets `value` aside in a file of its own named after `stem`, its name unique to this write, whole
/// or not at all; the path it wrote.
///
/// # Errors
/// When the file cannot be written.
pub(crate) fn write(
    dir: &Path,
    stem: &str,
    value: &impl Serialize,
) -> Result<PathBuf, HandoffError> {
    static WRITES: AtomicU64 = AtomicU64::new(0);
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let nonce = format!(
        "{}-{since}-{}",
        std::process::id(),
        WRITES.fetch_add(1, Ordering::Relaxed)
    );
    let path = dir.join(format!("{stem}{ASIDE}{nonce}{JSON}"));
    let tmp = dir.join(format!("{stem}{ASIDE}{nonce}{JSON}.tmp"));
    let text = format!("{}\n", serde_json::to_string_pretty(value)?);
    std::fs::write(&tmp, text).map_err(|source| HandoffError::Unwritable {
        path: tmp.clone(),
        source,
    })?;
    std::fs::rename(&tmp, &path).map_err(|source| HandoffError::Unwritable {
        path: path.clone(),
        source,
    })?;
    Ok(path)
}

/// The files of the run in `dir` named `prefix<nonce>.json`, in the order they were written (their
/// modification time, which a rename keeps), then by name.
fn named(dir: &Path, prefix: &str) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut all: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(prefix) && n.ends_with(JSON))
        })
        .collect();
    all.sort_by_cached_key(|p| {
        let written = std::fs::metadata(p).and_then(|m| m.modified()).ok();
        (written, p.clone())
    });
    all
}

/// The stems of the files a host sets aside: notes, and observations.
const STEMS: [&str; 2] = [crate::noted::STEM, crate::claude::observed::STEM];

/// The step's one snapshot of what is set aside, taken as it begins under the run's lock: every
/// file set aside, notes and observations alike, renamed as taken, so the step reads and forgets
/// those and no other. A file that cannot be renamed waits for the next step.
pub(crate) fn snapshot(dir: &Path) {
    for stem in STEMS {
        let (aside, taken) = (format!("{stem}{ASIDE}"), format!("{stem}{TAKEN}"));
        for file in named(dir, &aside) {
            let Some(name) = file.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let _left = std::fs::rename(&file, dir.join(name.replacen(&aside, &taken, 1)));
        }
    }
}

/// The files under `stem` the run's steps took and have not forgotten, in the order they were set
/// aside: the step's snapshot, those an earlier step took and failed before forgetting included.
pub(crate) fn taken(dir: &Path, stem: &str) -> Vec<PathBuf> {
    named(dir, &format!("{stem}{TAKEN}"))
}

/// A file the step took (`taken`) whose content could not be read, given its set-aside name back
/// then: the step's [`forget`] leaves it, and the next step's snapshot takes it again. The path it
/// waits at.
///
/// # Errors
/// When it cannot be renamed back: the step fails then, the file still taken, and the next step
/// reads it again. A step that fails here has forgotten no file under this file's stem; on the
/// Claude Code driver's submit, a notes file failing so fails the kind's step after that submit
/// already kept the observations it took in the run's own file (`host-observed.json`), forgot
/// their set-aside files and saved its memo — its retry takes those from the run's file, so nothing
/// is lost.
pub(crate) fn unread(taken: &Path) -> Result<PathBuf, HandoffError> {
    let name = taken
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    let back = taken.with_file_name(name.replacen(TAKEN, ASIDE, 1));
    std::fs::rename(taken, &back).map_err(|source| HandoffError::Unwritable {
        path: back.clone(),
        source,
    })?;
    Ok(back)
}

/// Forgets the files a step took and read — one it could not read has its set-aside name back
/// ([`unread`]); one set aside since keeps its name.
pub(crate) fn forget(dir: &Path, stem: &str) {
    for taken in named(dir, &format!("{stem}{TAKEN}")) {
        let _gone = std::fs::remove_file(taken);
    }
}

/// The first file the run in `dir` holds set aside or taken under `stem`, if any.
pub(crate) fn left(dir: &Path, stem: &str) -> Option<PathBuf> {
    named(dir, &format!("{stem}{TAKEN}"))
        .into_iter()
        .chain(named(dir, &format!("{stem}{ASIDE}")))
        .next()
}
