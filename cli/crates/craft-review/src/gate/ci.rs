//! CI as the gate's evidence when its own build is impossible (realm @nick/craft, nodes #482,
//! #487): cargo or cargo-clippy is missing or unstartable, the flake's dev shell did not enter,
//! cargo hit a toolchain mismatch (`E0514`), or cargo ended with no compiler error (a private
//! registry without a token, say) — never on timeout, spent budget, or cancellation — so the gate
//! reads the reviewer's CI map (node #483) and what GitHub reports for the head. CI informs, it
//! never certifies: a green mapped check is reported and the track stays unknown; a red one fails
//! it, a Block like a local red; a pending or absent one gives no signal. An entry one of whose
//! files changed since it was confirmed, or whose command is no longer found in them, is skipped
//! and the map named stale; one the workflows now refuse as `craft init --write` would — a sibling
//! job in any workflow claims its runs, a workflow added since included — is skipped with a note.
//! A working tree with uncommitted changes is not what CI built for its head, so CI is not read.
//! No map, no gh, no auth or no network: the gate stays as it was, with a note.

use super::check::{Acc, Cx};
use super::ci_read::seen;
use super::ci_verdict::{apply, unique, verdict};
use crate::project::{self, CiEntry};

const DIRTY: &str = "CI was not read: the working tree has uncommitted changes, so CI for HEAD does not cover it — the build signal stays unknown";
const NO_MAP: &str = "no CI map in the review profile, so the build signal stays unknown — `craft init --propose` proposes one";

/// Reads CI for the head and folds it into `acc`, whose build signal is unknown.
pub(super) fn from_ci(cx: &Cx<'_>, acc: &mut Acc) {
    if !cx.runner.can_start() {
        return;
    }
    let Some(projects) = cx.projects else {
        return;
    };
    let common = match ci_git(
        cx,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    ) {
        Ok(Some(dir)) => dir.trim().to_owned(),
        Ok(None) => return,
        Err(e) => {
            return acc.notes.push(format!(
                "the review profile could not be read ({e}): CI was not read"
            ));
        }
    };
    let map = match map(projects, &common) {
        Ok(m) => m,
        Err(note) => return acc.notes.push(note),
    };
    let map = matchable(map, cx.top, acc);
    let (fresh, stale): (Vec<&CiEntry>, Vec<&CiEntry>) = map.iter().partition(|e| e.fresh(cx.top));
    if !stale.is_empty() {
        acc.notes.push(stale_note(&stale, cx.top));
    }
    if fresh.is_empty() {
        return;
    }
    match ci_git(cx, &["status", "--porcelain", "--untracked-files=no"]) {
        Ok(Some(status)) if status.trim().is_empty() => {}
        Ok(Some(_)) => return acc.notes.push(DIRTY.to_owned()),
        Ok(None) => return,
        Err(e) => {
            return acc
                .notes
                .push(format!("CI was not read: no tree status ({e})"));
        }
    }
    let head = match ci_git(cx, &["rev-parse", "HEAD"]) {
        Ok(Some(h)) => h.trim().to_owned(),
        Ok(None) => return,
        Err(e) => {
            return acc
                .notes
                .push(format!("CI was not read: no head commit ({e})"));
        }
    };
    match seen(cx.runner, cx.top, &head) {
        Ok(s) => apply(acc, &verdict(&fresh, &s), head.get(..7).unwrap_or(&head)),
        Err(why) => {
            if !cx.runner.is_cancelled() {
                acc.notes.push(format!(
                    "CI was not read ({why}), so the build signal stays unknown"
                ));
            }
        }
    }
}

/// Runs a local git read in `cx.top` under the gate's cancel token and deadline. Returns
/// `Ok(None)` when the runner was cancelled or spent its budget so callers stop silently without
/// starting another subprocess or logging a misleading note.
pub(super) fn ci_git(cx: &Cx<'_>, args: &[&str]) -> Result<Option<String>, String> {
    if !cx.runner.can_start() {
        return Ok(None);
    }
    let top = cx.top.display().to_string();
    let mut full = Vec::with_capacity(args.len() + 2);
    full.extend(["-C", top.as_str()]);
    full.extend(args);
    match crate::sources::Git::local(cx.runner.cancel().clone(), cx.runner.deadline()).run(&full) {
        Ok(out) => Ok(Some(out)),
        Err(_) if cx.runner.is_cancelled() || cx.runner.left().is_zero() => Ok(None),
        Err(e) => Err(e),
    }
}

/// The entries of `map` the gate may read runs for; each other is skipped and named in `acc`'s
/// notes with [`skipped`]'s reason.
fn matchable(map: Vec<CiEntry>, top: &std::path::Path, acc: &mut Acc) -> Vec<CiEntry> {
    let mut live = Vec::new();
    for e in map {
        match skipped(&e, top) {
            Some(why) => acc.notes.push(format!(
                "the CI map entry `{}` was skipped: {why} — run `craft init --propose` to confirm it again",
                e.check
            )),
            None => live.push(e),
        }
    }
    live
}

/// Why no run is read for `e`: the shared [`CiEntry::unmatched`], which `craft init --propose`
/// names on the held entry too.
fn skipped(e: &CiEntry, top: &std::path::Path) -> Option<String> {
    e.unmatched(top).map(|why| why.to_string())
}

/// The CI map of the repository whose shared git directory is `common`, or the note why there is
/// none to read.
fn map(projects: &std::path::Path, common: &str) -> Result<Vec<CiEntry>, String> {
    let unread =
        |why: String| format!("the review profile could not be read ({why}): CI was not read");
    let path = project::profile_path_for(projects, common);
    match project::load(&path) {
        Ok(Some(p)) if !p.ci.is_empty() => Ok(p.ci),
        Ok(_) => Err(NO_MAP.to_owned()),
        Err(e) => Err(unread(e.to_string())),
    }
}

fn stale_note(stale: &[&CiEntry], top: &std::path::Path) -> String {
    let changed: Vec<String> = stale
        .iter()
        .flat_map(|e| {
            let files = e.changed(top);
            match (files.is_empty(), e.unfound(top)) {
                (true, Some(why)) => vec![format!("the entry of {} ({why})", e.check)],
                _ => files,
            }
        })
        .collect();
    let files = unique(changed.iter().map(String::as_str));
    let checks = unique(stale.iter().map(|e| e.check.as_str()));
    format!(
        "the CI map is stale: {} changed since it was confirmed, so {} skipped — run `craft init --propose` to confirm it again",
        files.join(", "),
        checks.join(", ")
    )
}
