//! The dead-code and test-health dimensions' parts of the graph: the audited functions outside
//! test files that no caller outside a test file calls — candidates, never findings —, and those
//! no test file calls, with the directories that hold most of them.

use std::collections::{BTreeMap, HashSet};

use craft_review::consumers::cbm::{Call, Defined, Rows};
use craft_review::consumers::{Whole, is_test_file};

use super::architecture::dir;
use super::{Audited, LIST_MAX, calls_of, gaps, listed};

/// How many directories the test-health part names.
const DIRS_MAX: usize = 15;

/// Who calls a function: from outside test files, from test files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum From {
    Code,
    Tests,
}

/// The audited functions outside test files no caller `from` calls, in file and line order; `main`
/// aside, which nothing in the code calls.
#[must_use]
pub fn uncalled(
    defined: &[Defined],
    calls: &[Call],
    audited: &Audited,
    from: From,
) -> Vec<Defined> {
    let called: HashSet<&Defined> = calls
        .iter()
        .filter(|c| is_test_file(&c.caller_file) == (from == From::Tests))
        .map(|c| &c.callee)
        .collect();
    let mut out: Vec<Defined> = defined
        .iter()
        .filter(|d| audited.contains(&d.file) && !is_test_file(&d.file) && d.name != "main")
        .filter(|d| !called.contains(d))
        .cloned()
        .collect();
    out.sort();
    out.dedup();
    out
}

fn line(d: &Defined) -> String {
    format!("`{}` — {}:{}", d.name, d.file, d.line)
}

/// The audited functions outside test files the graph holds.
fn judged(defined: &[Defined], audited: &Audited) -> usize {
    let set: HashSet<&Defined> = defined
        .iter()
        .filter(|d| audited.contains(&d.file) && !is_test_file(&d.file) && d.name != "main")
        .collect();
    set.len()
}

/// The functions and calls, or the line saying why the graph gave none. Calls cut at their row cap
/// give none: a call row the cut left out makes a live function look uncalled.
fn both(w: &Whole) -> Result<(&Rows<Defined>, &Rows<Call>), String> {
    let calls = calls_of(w)?;
    if calls.cut {
        return Err(format!(
            "The graph's calls were cut at {} rows: a function whose call rows the cut left out \
             would look uncalled, so the graph gives no uncalled functions and no counts here — \
             build your own picture from the code.\n",
            craft_review::consumers::cbm::WHOLE_ROWS
        ));
    }
    let defined = w
        .defined
        .as_ref()
        .map_err(|why| format!("The graph's functions could not be read: {why}.\n"))?;
    Ok((defined, calls))
}

/// The dead-code dimension's graph text.
#[must_use]
pub fn dead_code(w: &Whole, audited: &Audited) -> String {
    let (defined, calls) = match both(w) {
        Ok(b) => b,
        Err(line) => return line,
    };
    let found = uncalled(&defined.rows, &calls.rows, audited, From::Code);
    let lines: Vec<String> = found.iter().map(line).collect();
    format!(
        "{}Of {} audited function(s) outside test files, {} have no caller outside a test file in \
         the graph — candidates, in file order:\n{}",
        gaps(w, calls, true),
        judged(&defined.rows, audited),
        found.len(),
        listed(&lines, LIST_MAX)
    )
}

/// The test-health dimension's graph text.
#[must_use]
pub fn test_health(w: &Whole, audited: &Audited) -> String {
    let (defined, calls) = match both(w) {
        Ok(b) => b,
        Err(line) => return line,
    };
    let found = uncalled(&defined.rows, &calls.rows, audited, From::Tests);
    let total = judged(&defined.rows, audited);
    let mut by_dir: BTreeMap<&str, usize> = BTreeMap::new();
    for d in &found {
        *by_dir.entry(dir(&d.file)).or_default() += 1;
    }
    let mut dirs: Vec<(&str, usize)> = by_dir.into_iter().collect();
    dirs.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    let dir_lines: Vec<String> = dirs
        .iter()
        .map(|(d, n)| format!("`{d}`: {n} function(s) no test file calls"))
        .collect();
    let lines: Vec<String> = found.iter().map(line).collect();
    format!(
        "{}Of {total} audited function(s) outside test files, {} have a caller in a test file \
         and {} have none. The directories holding most of those:\n{}Those functions, in file \
         order:\n{}",
        gaps(w, calls, true),
        total - found.len().min(total),
        found.len(),
        listed(&dir_lines, DIRS_MAX),
        listed(&lines, LIST_MAX)
    )
}
