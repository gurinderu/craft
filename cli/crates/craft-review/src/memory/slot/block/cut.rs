//! The line a memory block names the records it withheld with.

use crate::memory::slot::SlotRecord;

/// How many of the cut records' ids are named.
const CUT_NAMED: usize = 20;

/// The line naming the records cut; '' when none was.
pub(super) fn cut_line(cut: &[&SlotRecord]) -> String {
    if cut.is_empty() {
        return String::new();
    }
    let mut ids: Vec<&str> = cut.iter().take(CUT_NAMED).map(|r| r.id.as_str()).collect();
    if cut.len() > CUT_NAMED {
        ids.push("…");
    }
    format!(
        "\n{} more record(s) in your slice withheld to keep this prompt small, farther from your files: {}",
        cut.len(),
        ids.join(", ")
    )
}
