//! What the code graph's whole-project rows say to each dimension, bounded to counts and short
//! lists so a prompt stays within its budget: the calls between directories and their cycles
//! ([`architecture`]), the functions no caller outside a test file calls, and those no test file
//! calls ([`callers`]). Only the audited files' functions are judged; a caller anywhere counts.

use std::collections::HashSet;

use craft_review::consumers::Whole;
use craft_review::consumers::cbm::{Call, Rows};

pub mod architecture;
pub mod callers;

/// The audited files, as the facts are scoped to them.
pub type Audited = HashSet<String>;

/// How many entries a list keeps.
pub const LIST_MAX: usize = 60;

/// A short list of `items`, `+N more` past [`LIST_MAX`].
pub(crate) fn listed(items: &[String], max: usize) -> String {
    let mut out: String = items.iter().take(max).map(|i| format!("- {i}\n")).collect();
    if items.len() > max {
        out.push_str(&format!(
            "- … and {} more not listed here\n",
            items.len() - max
        ));
    }
    out
}

/// What the graph left out of its answers, said once for each dimension: a question cut at its
/// row cap, rows that did not read, files the index left out; the functions' question counted
/// only `with_defined`.
pub(crate) fn gaps(w: &Whole, calls: &Rows<Call>, with_defined: bool) -> String {
    let defined = w.defined.as_ref().ok().filter(|_| with_defined);
    let mut out = Vec::new();
    if defined.is_some_and(|d| d.cut) || calls.cut {
        out.push(format!(
            "the graph's answers were cut at {} rows: what follows is partial, and a function \
             listed may have callers the cut left out",
            craft_review::consumers::cbm::WHOLE_ROWS
        ));
    }
    let odd = defined.map_or(0, |d| d.unreadable) + calls.unreadable;
    if odd > 0 {
        out.push(format!("{odd} of its rows did not read and are left out"));
    }
    if !w.unindexed.is_empty() || w.unindexed_cut {
        let cut = if w.unindexed_cut {
            ", a list itself cut"
        } else {
            ""
        };
        out.push(format!(
            "its index left out {} file(s) or directories{cut} — their calls are not in the \
             graph: {}",
            w.unindexed.len(),
            w.unindexed
                .iter()
                .take(10)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    if out.is_empty() {
        return String::new();
    }
    format!("GAPS: {}.\n", out.join("; "))
}

/// The calls the graph answered, or the line saying why it gave none.
pub(crate) fn calls_of(w: &Whole) -> Result<&Rows<Call>, String> {
    w.calls
        .as_ref()
        .map_err(|why| format!("The graph's calls could not be read: {why}.\n"))
}

#[cfg(test)]
mod tests;
