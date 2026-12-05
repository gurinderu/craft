//! The merge a record's history is told of: the one its scope check found, else one read by a
//! bounded probe (realm @nick/craft, node #874).

use craft_store::git::Probe;

use super::Run;
use crate::git;
use crate::memory::anchor::{Merged, Repo};

/// The merge of pull request `n` on the trunk's tip `tip`: the one the scope check found in `repo`,
/// else read by `run`, bounded as every history probe is; why not, when it could not be read.
pub(super) fn merge_on(
    repo: &Repo<'_>,
    tip: &str,
    n: u64,
    run: Run<'_>,
) -> Result<Option<String>, &'static str> {
    match repo.found_merge(n) {
        Some(Merged::At(c)) => return Ok(Some(c)),
        Some(Merged::Not) => return Ok(None),
        None => {}
    }
    let log = [
        "log",
        "--first-parent",
        "--no-show-signature",
        "--format=%H %s",
        tip,
    ];
    match run(&log) {
        Probe::Said(text) => Ok(git::merge_in(&text, n)),
        Probe::TimedOut => Err("git timed out reading the trunk"),
        Probe::Failed => Err("git failed reading the trunk"),
    }
}
