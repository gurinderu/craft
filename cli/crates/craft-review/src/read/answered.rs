//! Which models answered a lens task, as the run's task ledger says: only the one attempt answered
//! since the task was last left open, so a read never names another attempt's models.

use std::collections::BTreeMap;
use std::path::Path;

use craft_step::ledger::{self, Line};

use crate::state::Task;

/// The models the host said answered each attempt of each task that answered, by its id, as the
/// task ledger in `dir` holds them; a task with none is absent. `None` when the ledger cannot be
/// read whole — a line that does not read may be an answered attempt —, so no answering model is
/// known.
pub(super) fn answered_by(dir: &Path) -> Option<BTreeMap<String, Vec<Vec<String>>>> {
    let read = ledger::read(dir).ok().filter(|r| r.skipped == 0)?;
    let mut out: BTreeMap<String, Vec<Vec<String>>> = BTreeMap::new();
    for line in read.lines {
        if let Line::Attempt(a) = line
            && a.got == "answered"
        {
            let mut models = a.models;
            models.sort();
            models.dedup();
            out.entry(a.id).or_default().push(models);
        }
    }
    Some(out)
}

/// The count [`Reads::asked`](crate::read::Reads::asked) holds of a task the ledger could not be
/// read for: no attempt since it is ever taken to be the one answered.
pub(super) const UNKNOWN: usize = usize::MAX;

/// The models that gave `task` the answer it settled with: those of the one answered attempt the
/// ledger gained since the last submit that left the task unanswered (`asked`, the count it held
/// then). A task asked again — an answer refused, a stop that held it — keeps its earlier
/// attempts' lines, and the line of the attempt whose answer was taken may never have landed (a
/// driver killed before writing it): unless exactly one answered line came since, its models are
/// unknown, never another attempt's.
pub(super) fn answered<'a>(
    task: &Task,
    by: Option<&'a BTreeMap<String, Vec<Vec<String>>>>,
    asked: &BTreeMap<String, usize>,
) -> &'a [String] {
    let Some(by) = by else { return &[] };
    let lines = by.get(&task.id).map_or(&[][..], Vec::as_slice);
    let seen = asked.get(&task.id).copied().unwrap_or_default();
    match lines.get(seen..) {
        Some([one]) => one,
        _ => &[],
    }
}
