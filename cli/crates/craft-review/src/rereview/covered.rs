//! A prior round's rule cover carried without a model call while nothing it was judged on changed
//! (realm @nick/craft, node #847): a `covered` row naming its rule and the digest of what was
//! judged is carried with no adjudicator when git shows its file and the lint configuration
//! untouched since that round's head, the working tree included; once the recall is in, the
//! memory holds it or lets it go (`Memory::hold_covered`). And a finding repeating a prior still
//! live is left to the reconciliation that folds it into that prior, before any record sets it
//! aside.

use std::collections::BTreeSet;
use std::path::Path;

use serde_json::Value;

use super::Chain;
use crate::git;
use crate::ledger::{self, LedgerRow};
use crate::tool;

/// The paths whose change may change what Clippy reports or how a project rule reads it: every
/// Cargo manifest (its `[lints]` table, the workspace's included), Clippy's own configuration,
/// Cargo's, whose `rustflags` may set a lint's level, and the pinned toolchain, whose Clippy
/// decides which lints there are — a toolchain file's, or a flake's, whose dev shell the gate runs
/// Clippy in.
pub(crate) const LINT_CONFIG: [&str; 9] = [
    ":(glob)**/Cargo.toml",
    ":(glob)**/clippy.toml",
    ":(glob)**/.clippy.toml",
    ":(glob)**/.cargo/config.toml",
    ":(glob)**/.cargo/config",
    ":(glob)**/rust-toolchain",
    ":(glob)**/rust-toolchain.toml",
    ":(glob)**/flake.nix",
    ":(glob)**/flake.lock",
];

/// Whether a cover of `row` may be carried on [`LINT_CONFIG`] alone: a lens's finding, or
/// Clippy's. Another tool's configuration (statix, deadnix, rustfmt, semgrep, semver checks) is
/// not watched, so its finding's cover is judged again.
fn watched(row: &LedgerRow) -> bool {
    tool::finding_lenses(&row.finding())
        .iter()
        .all(|l| !tool::is_tool_lens(l) || l.starts_with("clippy"))
}

/// The paths among `pathspecs` changed in `top`'s repository since `head`, the working tree
/// included, and those git does not track yet; `None` when git cannot tell. A rename is named by
/// both its paths, so a file renamed away counts as changed.
pub(super) fn changed(top: &Path, head: &str, pathspecs: &[&str]) -> Option<Vec<String>> {
    let mut diff = vec!["diff", "--name-only", "--no-renames", "-z", head, "--"];
    diff.extend(pathspecs);
    let mut new = vec!["ls-files", "-z", "--others", "--exclude-standard", "--"];
    new.extend(pathspecs);
    let (diff, new) = (
        git::git_bytes(top, &diff).ok()?,
        git::git_bytes(top, &new).ok()?,
    );
    let names = diff.split(|b| *b == 0).chain(new.split(|b| *b == 0));
    Some(
        names
            .filter(|n| !n.is_empty())
            .map(|n| String::from_utf8_lossy(n).into_owned())
            .collect(),
    )
}

/// `file` as a path from the repository's top `top`, `.` for the whole tree; `None` when it
/// cannot be read as one, a row then judged again.
fn in_repo(file: &str, top: &str) -> Option<String> {
    let file = if file.is_empty() {
        "."
    } else {
        file.trim_end_matches('/')
    };
    if file == "." {
        return Some(".".into());
    }
    crate::anchor::within(file, top)
}

/// Whether `path`, as git names it, lies at or under `file`, `.` for the whole tree.
fn under(path: &str, file: &str) -> bool {
    file == "." || path == file || path.strip_prefix(file).is_some_and(|r| r.starts_with('/'))
}

/// The places in `ledger` of the `covered` rows whose cover may be carried without an adjudicator:
/// each names its rule and the digest of what was judged, its finding is a lens's or Clippy's, and
/// its file and the lint configuration are unchanged since the prior round's `head`, the working
/// tree included — a file git does not track yet counts as a change, and a row whose file is no
/// path in the repository is not carried; none when git cannot tell.
/// One look at the lint configuration and one at the rows' files, whatever their number; none when
/// no row names a path in the repository.
pub(super) fn quiet(cwd: &Path, head: &str, ledger: &[LedgerRow]) -> BTreeSet<usize> {
    let rows: Vec<(usize, &str)> = ledger
        .iter()
        .enumerate()
        .filter(|(_, r)| {
            r.disposition == "covered" && !r.covered_by.is_empty() && !r.rule_basis.is_empty()
        })
        .filter(|(_, r)| watched(r))
        .map(|(i, r)| (i, r.file.as_str()))
        .collect();
    if rows.is_empty() || head.is_empty() || head.starts_with('-') {
        return BTreeSet::new();
    }
    let Ok(top) = git::toplevel(cwd) else {
        return BTreeSet::new();
    };
    let root = top.to_string_lossy();
    let rows: Vec<(usize, String)> = rows
        .into_iter()
        .filter_map(|(i, f)| Some((i, in_repo(f, &root)?)))
        .collect();
    if rows.is_empty() || changed(&top, head, &LINT_CONFIG).is_none_or(|c| !c.is_empty()) {
        return BTreeSet::new();
    }
    let files: Vec<&str> = rows.iter().map(|(_, f)| f.as_str()).collect();
    let Some(touched) = changed(&top, head, &files) else {
        return BTreeSet::new();
    };
    rows.into_iter()
        .filter(|(_, f)| !touched.iter().any(|p| under(p, f)))
        .map(|(i, _)| i)
        .collect()
}

/// Whether `f` repeats a prior still live in this run — one that gates the verdict, which the
/// reconciliation after verification folds it into — so no record sets it aside before then.
#[must_use]
pub(crate) fn live_repeat(chain: &Chain, f: &Value) -> bool {
    chain
        .priors
        .iter()
        .any(|p| p.gates() && ledger::repeats(f, &p.row.finding(), p.located))
}

#[cfg(test)]
mod tests;
