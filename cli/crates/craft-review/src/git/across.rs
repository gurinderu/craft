//! A delta's base when the branch merged in commits the reviewed one lacked (realm @nick/craft,
//! node #923): `git diff --merge-base <reviewed>` would take in every commit that merge brought,
//! so the delta is read from a synthetic commit instead — the reviewed version with the last
//! merged parent merged in by `git merge-tree --write-tree`, a conflict kept with its markers so
//! the branch's resolution is part of the delta. A file both the delta and that parent's own
//! change touch is a seam: the lenses are given the parent's change of it as context only.

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::{Diff, GitError, Since};

/// The namespace of the refs that keep synthetic bases reachable.
const KEEP: &str = "refs/craft/delta/";

/// How long a keep ref stands before a later write lets it go.
const KEEP_FOR_SECS: u64 = 7 * 24 * 60 * 60;

/// How a delta was read across a merge in it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Across {
    /// The last merge that brought commits the reviewed one lacked.
    pub merge: String,
    /// Its parent that brought them, merged into the synthetic base.
    pub parent: String,
    /// Origin's default branch that parent was found on; empty when none resolved, the parent
    /// then taken as the trunk's because the reviewed commit is not its ancestor.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub trunk: String,
    /// The synthetic commit the delta starts at; empty when none could be made (`fallback`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub synthetic: String,
    /// The ref that keeps it reachable ([`keep`]); empty when none could be written.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub keep: String,
    /// The paths whose merge conflicted, kept with their markers at the synthetic base.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conflicted: Vec<String>,
    /// The delta's files the parent's own change touches too.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub seams: Vec<String>,
    /// Why no synthetic commit was made: the delta then holds the commits the merge brought.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub fallback: String,
}

impl Across {
    /// The command that shows the merged parent's own change of `file`, from where it and the
    /// reviewed commit `base` meet, each word quoted for a shell.
    #[must_use]
    pub fn main_change(&self, base: &str, file: &str) -> String {
        let range = format!("{base}...{}", self.parent);
        format!("git diff {} -- {}", quoted(&range), quoted(file))
    }
}

/// `s` single-quoted for a shell, as the prompts quote a revision.
fn quoted(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

/// What `git merge-tree --write-tree` of two commits gave: the tree and its conflicted paths, or
/// why it gave nothing.
pub(crate) type MergeTree<'a> =
    &'a dyn Fn(&Path, &str, &str) -> Result<(String, Vec<String>), String>;

/// `diff`, a delta's change, read from a synthetic base when the commits from its merge-base to
/// `HEAD` hold a merge bringing commits the merge-base lacks; `diff` as it is otherwise. `scope`
/// confines the files as the run's.
///
/// # Errors
/// When git cannot list the merges or reread the change.
pub fn read(cwd: &Path, diff: Diff, scope: Option<&str>) -> Result<Diff, GitError> {
    read_with(cwd, diff, scope, &merge_tree)
}

/// [`read`], `merge_tree` making the merge's tree.
pub(crate) fn read_with(
    cwd: &Path,
    mut diff: Diff,
    scope: Option<&str>,
    merge_tree: MergeTree<'_>,
) -> Result<Diff, GitError> {
    let base = diff.merge_base.clone();
    let Some((merge, parent, trunk)) = last_brought(cwd, &base, &diff.head)? else {
        return Ok(diff);
    };
    let mut across = Across {
        merge,
        parent,
        trunk,
        ..Across::default()
    };
    let made = merge_tree(cwd, &base, &across.parent).and_then(|(tree, conflicted)| {
        Ok((commit_tree(cwd, &tree, &base, &across.parent)?, conflicted))
    });
    let read = made.and_then(|(synthetic, conflicted)| {
        reread(cwd, (&synthetic, &base, &across.parent), scope)
            .map(|change| (synthetic, conflicted, change))
    });
    match read {
        Ok((synthetic, conflicted, (files, stat, log, seams))) => {
            (diff.files, diff.stat, diff.log) = (files, stat, log);
            across.seams = seams;
            across.keep = keep(cwd, &synthetic).unwrap_or_default();
            across.conflicted = conflicted;
            across.synthetic = synthetic;
        }
        // The delta is then read as before, the merge's commits in it, and says so.
        Err(why) => across.fallback = why,
    }
    diff.across = Some(across);
    Ok(diff)
}

/// The change from `synthetic` — its files, stat, log and seams over `base` and `parent` — or why
/// it could not be read.
fn reread(
    cwd: &Path,
    (synthetic, base, parent): (&str, &str, &str),
    scope: Option<&str>,
) -> Result<(Vec<String>, String, String, Vec<String>), String> {
    let why = |e: GitError| {
        format!("the change could not be read from the synthetic base {synthetic}: {e}")
    };
    let (files, stat) = super::changed(cwd, Since::Commit(synthetic), scope).map_err(why)?;
    let log =
        super::git(cwd, &["log", "--format=%B", &format!("{synthetic}..HEAD")]).map_err(why)?;
    let seams = seams(cwd, base, parent, &files).map_err(why)?;
    Ok((files, stat, log.trim().to_owned(), seams))
}

/// The last merge from `base` to `head` with a parent beyond the first that brings commits `base`
/// lacks and is the trunk's, that parent, and the trunk: with origin's default branch known, a
/// parent on it — which may hold the reviewed commit itself once it merged there —; a parent on
/// no trunk is a branch of the branch's own, forked before the review or after it, and stays in
/// the delta. With no trunk known, a parent `base` is no ancestor of is taken as the trunk's, the
/// trunk named empty. Only the last is taken: the trunk moves forward, so its last merge holds
/// every earlier one; an earlier parent it does not hold stays in the delta, read in full.
fn last_brought(
    cwd: &Path,
    base: &str,
    head: &str,
) -> Result<Option<(String, String, String)>, GitError> {
    let range = format!("{base}..{head}");
    let args = ["rev-list", "--merges", "--topo-order", "--parents", &range];
    let listed = super::git(cwd, &args)?;
    let trunk = super::trunk(cwd);
    for line in listed.lines() {
        let mut ids = line.split_whitespace();
        let (Some(merge), Some(_first)) = (ids.next(), ids.next()) else {
            continue;
        };
        for parent in ids {
            let lacked = !super::holds(cwd, base, parent);
            let trunks = match trunk.as_deref() {
                Some(t) => super::holds(cwd, t, parent),
                None => !super::holds(cwd, parent, base),
            };
            if lacked && trunks {
                let named = trunk.unwrap_or_default();
                return Ok(Some((merge.to_owned(), parent.to_owned(), named)));
            }
        }
    }
    Ok(None)
}

/// Of `files`, those the parent's own change touches: from where it and `base` meet to it.
fn seams(cwd: &Path, base: &str, parent: &str, files: &[String]) -> Result<Vec<String>, GitError> {
    let range = format!("{base}...{parent}");
    let theirs = super::git(cwd, &["diff", "--name-only", "-z", "-M", &range])?;
    let theirs: Vec<&str> = theirs.split('\0').filter(|f| !f.is_empty()).collect();
    Ok(files
        .iter()
        .filter(|f| theirs.contains(&f.as_str()))
        .cloned()
        .collect())
}

/// Keeps `synthetic` reachable under `refs/craft/delta/<sha>`, its reflog dating the write, and
/// lets go of every other such ref written over a week ago; the ref, `None` when git refused it.
#[must_use]
pub fn keep(cwd: &Path, synthetic: &str) -> Option<String> {
    let name = format!("{KEEP}{synthetic}");
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    for (old, oid) in kept(cwd) {
        if old != name {
            let_go_stale(cwd, &old, &oid, now);
        }
    }
    // Writing the same commit again leaves its reflog, and so its age, as it was: let it go first,
    // so the write below dates it now and no other run's cleanup takes a base this run reads.
    let_go(cwd, &name, synthetic);
    let args = [
        "update-ref",
        "--create-reflog",
        "-m",
        "craft: delta base",
        &name,
        synthetic,
    ];
    super::git(cwd, &args).ok().map(|_| name)
}

/// Deletes the keep ref `name` while it still names `old`, as it was read: one another run
/// rewrote since stays. Whether it was deleted.
pub(crate) fn let_go(cwd: &Path, name: &str, old: &str) -> bool {
    super::git(cwd, &["update-ref", "-d", name, old]).is_ok()
}

/// Lets the keep ref `name` go when, read now, it was last written over a week before `now`, or
/// its reflog does not say when: its age is read at the moment it is let go, not when the refs
/// were listed, so a ref another run kept again since stays. The name holds the commit, so the
/// commit fence of [`let_go`] cannot tell a ref kept again from the one listed; this read can,
/// short of a write between it and the deletion. Whether it was let go.
pub(crate) fn let_go_stale(cwd: &Path, name: &str, oid: &str, now: u64) -> bool {
    let stale = last_written(cwd, name).is_none_or(|t| now.saturating_sub(t) > KEEP_FOR_SECS);
    stale && let_go(cwd, name, oid)
}

/// Each keep ref and the commit it names.
pub(crate) fn kept(cwd: &Path) -> Vec<(String, String)> {
    let format = "--format=%(refname) %(objectname)";
    let listed = super::git(cwd, &["for-each-ref", format, KEEP]).unwrap_or_default();
    listed
        .lines()
        .filter_map(|l| l.split_once(' '))
        .map(|(r, oid)| (r.to_owned(), oid.to_owned()))
        .collect()
}

/// When the ref `name` was last written, by its reflog; `None` when the reflog does not say.
fn last_written(cwd: &Path, name: &str) -> Option<u64> {
    let args = ["reflog", "show", "-1", "--date=unix", "--format=%gd", name];
    let said = super::git(cwd, &args).ok()?;
    said.trim()
        .rsplit_once("@{")?
        .1
        .strip_suffix('}')?
        .parse()
        .ok()
}

/// Keeps the run's synthetic base dated now, so no week's cleanup takes a base a running run
/// reads, and makes it again first when it is gone — a run stopped past the week, its ref let go
/// and the commit pruned: the merge is the same, and so is the commit. Nothing for any other run.
///
/// # Errors
/// Why the base could not be made again, or kept.
pub fn touch(cwd: &Path, diff: &Diff) -> Result<(), String> {
    let Some(a) = diff.across.as_ref().filter(|a| !a.synthetic.is_empty()) else {
        return Ok(());
    };
    if !super::has_commit(cwd, &a.synthetic) {
        let (base, parent) = (&diff.merge_base, &a.parent);
        let made = merge_tree(cwd, base, parent)
            .and_then(|(tree, _)| commit_tree(cwd, &tree, base, parent))
            .map_err(|e| {
                format!(
                    "the delta's synthetic base {} is gone and could not be made again: {e}",
                    a.synthetic
                )
            })?;
        if made != a.synthetic {
            return Err(format!(
                "the delta's synthetic base {} is gone, and merging {parent} into {base} again made {made}: the run reads a base it no longer has",
                a.synthetic
            ));
        }
    }
    keep(cwd, &a.synthetic).map(|_| ()).ok_or_else(|| {
        format!("the delta's synthetic base {} could not be kept under {KEEP}: a cleanup may let it go while the run reads it", a.synthetic)
    })
}

/// `git merge-tree --write-tree` of `ours` and `theirs`: the tree, conflicts kept with their
/// markers, and the paths that conflicted; why not when this git cannot run it (2.38 or later can).
pub(crate) fn merge_tree(
    cwd: &Path,
    ours: &str,
    theirs: &str,
) -> Result<(String, Vec<String>), String> {
    let (tree, conflicted, _) = merged(cwd, &[ours, theirs], "2.38")?;
    Ok((tree, conflicted))
}

/// The tree that `commit`'s own change makes when replayed onto the commit `onto`, as a rebase
/// replays it; `None` when it conflicts there. Why not when this git cannot run it (2.40 or later
/// can) or `commit` has no parent.
pub(crate) fn replayed(cwd: &Path, commit: &str, onto: &str) -> Result<Option<String>, String> {
    let from = format!("--merge-base={commit}^");
    let (tree, _, clean) = merged(cwd, &[&from, onto, commit], "2.40")?;
    Ok(clean.then_some(tree))
}

/// What `git merge-tree --write-tree` says of `what`, its last words: the tree, the paths that
/// conflicted, and whether it merged cleanly, which the paths alone do not say (a directory one
/// side renamed may conflict and name none). `needs` is the first git that knows those words.
fn merged(cwd: &Path, what: &[&str], needs: &str) -> Result<(String, Vec<String>, bool), String> {
    let mut args = vec![
        "merge-tree",
        "--write-tree",
        "-z",
        "--name-only",
        "--no-messages",
    ];
    args.extend(what);
    let out = super::local(cwd, &args)
        .output()
        .map_err(|e| format!("git could not be run: {e}"))?;
    let failed = || {
        let said = String::from_utf8_lossy(&out.stderr);
        let said = said.lines().next().unwrap_or("").trim().to_owned();
        let code = out
            .status
            .code()
            .map_or_else(|| "none".into(), |c| c.to_string());
        format!(
            "`git merge-tree --write-tree` failed (it needs git {needs} or later; exit {code}): {said}"
        )
    };
    if !matches!(out.status.code(), Some(0 | 1)) {
        return Err(failed());
    }
    let (tree, conflicted) = written(&String::from_utf8_lossy(&out.stdout)).ok_or_else(failed)?;
    Ok((tree, conflicted, out.status.success()))
}

/// The tree and the conflicted paths `git merge-tree --write-tree -z --name-only` printed: `None`
/// when its first field is no object name, as a git that read the words otherwise would print.
fn written(text: &str) -> Option<(String, Vec<String>)> {
    let mut parts = text.split('\0');
    let tree = parts.next().unwrap_or("").trim();
    if tree.len() < 40 || !tree.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let conflicted = parts.filter(|p| !p.is_empty()).map(str::to_owned).collect();
    Some((tree.to_owned(), conflicted))
}

/// The commit of `tree` whose parents are `ours` and `theirs`: its author, committer and dates
/// fixed, so the same merge makes the same commit, and never signed — it is no one's commit, only
/// an object the diff starts at.
fn commit_tree(cwd: &Path, tree: &str, ours: &str, theirs: &str) -> Result<String, String> {
    let message = format!("craft: synthetic delta base, {ours} with {theirs} merged in");
    let args = [
        "-c",
        "commit.gpgSign=false",
        "commit-tree",
        tree,
        "-p",
        ours,
        "-p",
        theirs,
        "-m",
        &message,
    ];
    let mut cmd = super::local(cwd, &args);
    for who in ["AUTHOR", "COMMITTER"] {
        cmd.env(format!("GIT_{who}_NAME"), "craft")
            .env(format!("GIT_{who}_EMAIL"), "craft@localhost")
            .env(format!("GIT_{who}_DATE"), "@0 +0000");
    }
    let out = cmd
        .output()
        .map_err(|e| format!("git could not be run: {e}"))?;
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned());
    }
    let said = String::from_utf8_lossy(&out.stderr);
    Err(format!(
        "`git commit-tree` of the merged tree failed: {}",
        said.trim()
    ))
}

#[cfg(test)]
mod tests;
