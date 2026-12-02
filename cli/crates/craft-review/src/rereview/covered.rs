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

/// The paths whose change may change what a lint reports or how a project rule reads it: every
/// Cargo manifest (its `[lints]` table, the workspace's included), Clippy's own configuration
/// and Cargo's, whose `rustflags` may set a lint's level.
pub(crate) const LINT_CONFIG: [&str; 5] = [
    ":(glob)**/Cargo.toml",
    ":(glob)**/clippy.toml",
    ":(glob)**/.clippy.toml",
    ":(glob)**/.cargo/config.toml",
    ":(glob)**/.cargo/config",
];

/// Whether `file` and the lint configuration are unchanged in `cwd`'s repository since `head`, the
/// working tree included — a configuration file git does not track yet counts as a change; false
/// when git cannot tell.
fn unchanged(cwd: &Path, head: &str, file: &str) -> bool {
    let Ok(top) = git::toplevel(cwd) else {
        return false;
    };
    if head.is_empty() || head.starts_with('-') {
        return false;
    }
    let file = if file.is_empty() { "." } else { file };
    let mut diff = vec!["diff", "--quiet", head, "--", file];
    diff.extend(LINT_CONFIG);
    let mut new = vec!["ls-files", "--others", "--exclude-standard", "--", file];
    new.extend(LINT_CONFIG);
    git::git(&top, &diff).is_ok() && git::git(&top, &new).is_ok_and(|out| out.trim().is_empty())
}

/// The places in `ledger` of the `covered` rows whose cover may be carried without an adjudicator:
/// each names its rule and the digest of what was judged, and its file and the lint configuration
/// are unchanged since the prior round's `head`.
pub(super) fn quiet(cwd: &Path, head: &str, ledger: &[LedgerRow]) -> BTreeSet<usize> {
    ledger
        .iter()
        .enumerate()
        .filter(|(_, r)| {
            r.disposition == "covered" && !r.covered_by.is_empty() && !r.rule_basis.is_empty()
        })
        .filter(|(_, r)| unchanged(cwd, head, &r.file))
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
