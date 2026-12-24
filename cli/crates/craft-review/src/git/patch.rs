//! The patches a line of commits makes, by `git patch-id --verbatim`: the same id for the same
//! change wherever it stands, whitespace and all. The same id is not yet the same change: it leaves
//! out where a hunk stands in its file, and, after a binary file, the path of one with no text
//! (observed on git 2.56), so [`crate::chain::rebase`] replays the commit too (realm @nick/craft,
//! node #1059).

use std::collections::BTreeMap;
use std::io::Write as _;
use std::path::Path;
use std::process::Stdio;

use super::{GitError, git, local, not_an_option};

/// The patch id of each commit that makes a patch.
pub(crate) type Ids = BTreeMap<String, String>;

/// A diff that depends on nothing but the two trees and the repository's attributes: whole
/// blob names, so a binary file's change is told by its content.
const DIFF: &[&str] = &[
    "diff-tree",
    "--stdin",
    "-p",
    "-U3",
    "--full-index",
    "--no-renames",
    "--no-ext-diff",
    "--no-textconv",
    "--no-color",
    "--ignore-submodules=none",
];
const PATCH_ID: &[&str] = &["patch-id", "--verbatim"];

/// The commits after `from` up to `to`, oldest first; `None` when a merge is among them.
///
/// # Errors
/// When a revision is spelled as an option or `git` fails.
pub(crate) fn commits(cwd: &Path, from: &str, to: &str) -> Result<Option<Vec<String>>, GitError> {
    not_an_option(cwd, &[from, to])?;
    let range = format!("{from}..{to}");
    if !git(cwd, &["rev-list", "-n1", "--min-parents=2", &range])?.is_empty() {
        return Ok(None);
    }
    let out = git(cwd, &["rev-list", "--reverse", &range])?;
    Ok(Some(out.lines().map(str::to_owned).collect()))
}

/// The patch id of each commit after `from` up to `to`; one that changes nothing has none.
///
/// # Errors
/// When a revision is spelled as an option, `git` fails, or a patch holds a NUL byte, past which
/// `git patch-id` reads nothing of a line, so two patches unlike there get one id (observed on git
/// 2.56: git takes a file for text by its first 8000 bytes).
pub(crate) fn ids(cwd: &Path, from: &str, to: &str) -> Result<Ids, GitError> {
    not_an_option(cwd, &[from, to])?;
    let range = format!("{from}..{to}");
    let mut list = local(cwd, &["rev-list", "--reverse", &range])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(GitError::Spawn)?;
    let listed = list.stdout.take().map_or_else(Stdio::null, Stdio::from);
    let diff = local(cwd, DIFF).stdin(listed).output();
    let list = list.wait().map_err(GitError::Spawn)?;
    let diff = diff.map_err(GitError::Spawn)?;
    if !list.success() || !diff.status.success() {
        return Err(failed("diff-tree", &diff.stderr));
    }
    if diff.stdout.contains(&0) {
        return Err(failed("patch-id", b"a patch holds a NUL byte"));
    }
    let out = String::from_utf8(told(cwd, &diff.stdout)?).map_err(GitError::NotUtf8)?;
    let pairs = out.lines().filter_map(|l| l.split_once(' '));
    Ok(pairs.map(|(id, c)| (c.to_owned(), id.to_owned())).collect())
}

/// What `git patch-id` says of `patches`.
fn told(cwd: &Path, patches: &[u8]) -> Result<Vec<u8>, GitError> {
    let mut run = local(cwd, PATCH_ID)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(GitError::Spawn)?;
    let stdin = run.stdin.take();
    // Written beside the reading: it answers as it reads, and neither pipe may fill.
    let (wrote, out) = std::thread::scope(|s| {
        let wrote = s.spawn(move || stdin.is_some_and(|mut i| i.write_all(patches).is_ok()));
        let out = run.wait_with_output();
        (wrote.join().unwrap_or(false), out)
    });
    let out = out.map_err(GitError::Spawn)?;
    if !wrote || !out.status.success() {
        return Err(failed("patch-id", &out.stderr));
    }
    Ok(out.stdout)
}

fn failed(command: &str, stderr: &[u8]) -> GitError {
    GitError::Failed {
        command: command.to_owned(),
        stderr: String::from_utf8_lossy(stderr).trim().to_owned(),
    }
}
