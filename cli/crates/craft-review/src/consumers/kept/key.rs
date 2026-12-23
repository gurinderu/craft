//! What a kept graph answer follows from (realm @nick/craft, node #89), and the file it is kept
//! in under that key.

use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::consumers::symbols::Symbol;
use crate::git::{Diff, Since};

/// What a graph answer follows from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::consumers) struct Key {
    craft: String,
    tool: String,
    walk: String,
    top: String,
    head: String,
    since: String,
    worktree: String,
    files: Vec<String>,
    metrics: bool,
    symbols: Vec<(String, String, u32)>,
}

/// The key of the answer `tool` gives for the change `diff` of the checkout `top`, whose symbols
/// are `found`, the numbers asked when `metrics`; `None` when the head, craft's program or the
/// graph's cannot be named, and nothing is kept.
pub(in crate::consumers) fn key(
    top: &Path,
    diff: &Diff,
    (tool, walk): (&str, String),
    found: &[Symbol],
    metrics: bool,
) -> Option<Key> {
    if diff.head.is_empty() {
        return None;
    }
    let since = match diff.since() {
        Since::MergeBase(c) => format!("merge-base {c}"),
        Since::Commit(c) => format!("commit {c}"),
    };
    let craft = std::env::current_exe().ok()?.display().to_string();
    Some(Key {
        craft: format!("{} {}", env!("CARGO_PKG_VERSION"), identity(&craft)?),
        tool: identity(tool)?,
        walk,
        top: top.canonicalize().ok()?.display().to_string(),
        head: diff.head.clone(),
        since,
        worktree: diff.worktree.clone(),
        files: diff.files.clone(),
        metrics,
        symbols: found
            .iter()
            .map(|s| (s.name.clone(), s.file.clone(), s.line))
            .collect(),
    })
}

impl Key {
    /// Whether an answer may be kept under this key: the index it came from named this key's head
    /// (`index_head`), and the checkout still stands at that head with the same uncommitted
    /// changes, read again now — a commit or an edit while the graph was asked makes it another
    /// key's answer.
    pub(in crate::consumers) fn still_at(&self, index_head: &str) -> bool {
        let top = Path::new(&self.top);
        let head = crate::git::git(top, &["rev-parse", "HEAD"]);
        index_head == self.head
            && head.is_ok_and(|h| h.trim() == self.head)
            && crate::git::worktree(top).is_ok_and(|w| w == self.worktree)
    }
}

/// The program `tool` names, as the path it resolves to with its size and modification time, so
/// another build of it is another key; `None` when it cannot be found.
fn identity(tool: &str) -> Option<String> {
    let real = located(tool, std::env::var_os("PATH"), std::env::consts::EXE_SUFFIX)?
        .canonicalize()
        .ok()?;
    let m = real.metadata().ok()?;
    let at = m
        .modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_nanos();
    Some(format!("{} {} {at}", real.display(), m.len()))
}

/// `tool` with `suffix` appended unless it already ends with it (case-insensitively).
pub(super) fn exe_name(tool: &str, suffix: &str) -> String {
    if tool
        .get(tool.len().saturating_sub(suffix.len())..)
        .is_some_and(|tail| tail.eq_ignore_ascii_case(suffix))
    {
        tool.to_owned()
    } else {
        format!("{tool}{suffix}")
    }
}

/// Where `tool` is: itself when it is a path of more than one component, else the first file of
/// its name (carrying `suffix` if not already present) on `path`.
pub(super) fn located(
    tool: &str,
    path: Option<std::ffi::OsString>,
    suffix: &str,
) -> Option<PathBuf> {
    if Path::new(tool).components().count() > 1 {
        return Some(PathBuf::from(tool));
    }
    let named = exe_name(tool, suffix);
    std::env::split_paths(&path?)
        .map(|d| d.join(&named))
        .find(|p| p.is_file())
}

/// Whether the program `tool` names is there to be run; it is not run to see.
#[must_use]
pub fn there(tool: &str) -> bool {
    located(tool, std::env::var_os("PATH"), std::env::consts::EXE_SUFFIX)
        .is_some_and(|p| p.is_file())
}

/// The name `key` is kept and locked under: the digest of all it holds.
pub(super) fn digest(key: &Key) -> String {
    let json = serde_json::to_string(key).unwrap_or_default();
    Sha256::digest(json.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The file of `key` under `dir`.
pub(super) fn file(dir: &Path, key: &Key) -> PathBuf {
    dir.join(format!("{}.json", digest(key)))
}
