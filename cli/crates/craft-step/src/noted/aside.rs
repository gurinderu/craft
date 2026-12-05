//! Notes set aside by a host that holds no lock on the run — the native driver, whose round ended
//! with no submit while another process may hold the run — each in a file of its own,
//! `host-degraded.aside-<nonce>.json`, written whole or not at all. Nothing but its writer creates
//! it and no step rewrites it, so no step that holds the run can drop it: the step that takes the
//! run's answers renames each to `host-degraded.taken-<nonce>.json` under the run's lock, reads it,
//! and forgets only what it took once its state holds the notes. One set aside after that step took
//! its notes keeps its name, and waits for the next.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::handoff::HandoffError;

/// What names a file set aside.
const ASIDE: &str = "host-degraded.aside-";
/// What names a file a step took and has not forgotten yet.
const TAKEN: &str = "host-degraded.taken-";
const JSON: &str = ".json";

/// Sets `notes` aside in a file of its own, its name unique to this write, whole or not at all;
/// the path it wrote, `None` when there is no note.
///
/// # Errors
/// When the file cannot be written.
pub fn set_aside(dir: &Path, notes: &[String]) -> Result<Option<PathBuf>, HandoffError> {
    static WRITES: AtomicU64 = AtomicU64::new(0);
    let mut kept = Vec::new();
    crate::take::note(&mut kept, notes);
    if kept.is_empty() {
        return Ok(None);
    }
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let nonce = format!(
        "{}-{since}-{}",
        std::process::id(),
        WRITES.fetch_add(1, Ordering::Relaxed)
    );
    let path = dir.join(format!("{ASIDE}{nonce}{JSON}"));
    let tmp = dir.join(format!("{ASIDE}{nonce}{JSON}.tmp"));
    let text = format!("{}\n", serde_json::to_string_pretty(&kept)?);
    std::fs::write(&tmp, text).map_err(|source| HandoffError::Unwritable {
        path: tmp.clone(),
        source,
    })?;
    std::fs::rename(&tmp, &path).map_err(|source| HandoffError::Unwritable {
        path: path.clone(),
        source,
    })?;
    Ok(Some(path))
}

/// The files of the run in `dir` named `prefix<nonce>.json`, in name order.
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
    all.sort();
    all
}

/// Takes every file set aside — renamed as taken, so a later [`forget`] removes it — and returns
/// the files taken, those taken before and not yet forgotten included. A file that cannot be
/// renamed is read where it is, and taken again next time.
pub(super) fn take(dir: &Path) -> Vec<PathBuf> {
    for aside in named(dir, ASIDE) {
        let Some(name) = aside.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        // One that cannot be renamed is read where it is below.
        let _left = std::fs::rename(&aside, dir.join(name.replacen(ASIDE, TAKEN, 1)));
    }
    [named(dir, TAKEN), named(dir, ASIDE)].concat()
}

/// Forgets the files a step took; one set aside since keeps its name.
pub(super) fn forget(dir: &Path) {
    for taken in named(dir, TAKEN) {
        let _gone = std::fs::remove_file(taken);
    }
}

/// The first file of notes the run in `dir` holds set aside or taken, if any.
pub(super) fn left(dir: &Path) -> Option<PathBuf> {
    named(dir, TAKEN)
        .into_iter()
        .chain(named(dir, ASIDE))
        .next()
}
