//! What a host that holds no lock on the run sets aside for its next step — a round's degraded notes
//! (the native driver) or its observations (the Claude Code driver), whose submit found another
//! process holding the run — each in a file of its own, `<stem>.aside-<nonce>.json`, written whole
//! or not at all. Nothing but its writer creates it and no step rewrites it, so no step that holds
//! the run can drop it: the step that takes it renames each to `<stem>.taken-<nonce>.json` under the
//! run's lock, reads it, and forgets only what it took once the run holds it. One set aside after
//! that step took its files keeps its name, and waits for the next.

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
pub(crate) fn take(dir: &Path, stem: &str) -> Vec<PathBuf> {
    let (aside, taken) = (format!("{stem}{ASIDE}"), format!("{stem}{TAKEN}"));
    for file in named(dir, &aside) {
        let Some(name) = file.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        // One that cannot be renamed is read where it is below.
        let _left = std::fs::rename(&file, dir.join(name.replacen(&aside, &taken, 1)));
    }
    [named(dir, &taken), named(dir, &aside)].concat()
}

/// Forgets the files a step took; one set aside since keeps its name.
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
