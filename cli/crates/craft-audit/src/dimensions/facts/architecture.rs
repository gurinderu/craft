//! The architecture dimension's part of the graph: the calls between the audited directories,
//! test files aside, summed by directory pair, and the cycles among them — each a strongly
//! connected set of directories, its weakest edges first, as the places a cut would break it.

use std::collections::{BTreeMap, BTreeSet};

use craft_review::consumers::{Whole, is_test_file};

use super::{Audited, calls_of, gaps, listed};

/// How many directory edges and cycles are listed.
const EDGES_MAX: usize = 30;
const CYCLES_MAX: usize = 10;
/// How many directories and edges of one cycle are named.
const CYCLE_DIRS: usize = 12;
const CYCLE_EDGES: usize = 6;

/// A directory pair and how many calls go from the first into the second.
pub type Edges = BTreeMap<(String, String), u64>;

/// The directory of `path`, `.` for one at the root.
#[must_use]
pub fn dir(path: &str) -> &str {
    path.rsplit_once('/').map_or(".", |(d, _)| d)
}

/// The calls between directories of audited, non-test files, summed.
#[must_use]
pub fn edges(w: &Whole, audited: &Audited) -> Edges {
    let mut out = Edges::new();
    let Ok(calls) = &w.calls else { return out };
    for c in &calls.rows {
        let (from, to) = (c.caller_file.as_str(), c.callee.file.as_str());
        let kept = |f: &str| audited.contains(f) && !is_test_file(f);
        if !kept(from) || !kept(to) || dir(from) == dir(to) {
            continue;
        }
        *out.entry((dir(from).to_owned(), dir(to).to_owned()))
            .or_default() += c.count;
    }
    out
}

/// The strongly connected sets of two or more directories `edges` holds, largest first.
#[must_use]
pub fn cycles(edges: &Edges) -> Vec<Vec<String>> {
    let nodes: BTreeSet<&str> = edges
        .keys()
        .flat_map(|(a, b)| [a.as_str(), b.as_str()])
        .collect();
    let mut forward: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    let mut backward: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (a, b) in edges.keys() {
        forward.entry(a).or_default().push(b);
        backward.entry(b).or_default().push(a);
    }
    let reach = |from: &str, adj: &BTreeMap<&str, Vec<&str>>| -> BTreeSet<String> {
        let mut seen = BTreeSet::from([from.to_owned()]);
        let mut todo = vec![from];
        while let Some(n) = todo.pop() {
            for &next in adj.get(n).into_iter().flatten() {
                if seen.insert(next.to_owned()) {
                    todo.push(next);
                }
            }
        }
        seen
    };
    let mut placed: BTreeSet<String> = BTreeSet::new();
    let mut out: Vec<Vec<String>> = Vec::new();
    for n in nodes {
        if placed.contains(n) {
            continue;
        }
        let back = reach(n, &backward);
        let set: Vec<String> = reach(n, &forward).intersection(&back).cloned().collect();
        placed.extend(set.iter().cloned());
        if set.len() > 1 {
            out.push(set);
        }
    }
    out.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
    out
}

fn edge_line(((a, b), n): (&(String, String), &u64)) -> String {
    format!("`{a}` → `{b}`: {n} call(s)")
}

/// One cycle as a line: its directories, and its fewest-call edges.
fn cycle_line(set: &[String], edges: &Edges) -> String {
    let mut inner: Vec<(&(String, String), &u64)> = edges
        .iter()
        .filter(|((a, b), _)| set.contains(a) && set.contains(b))
        .collect();
    inner.sort_by_key(|(_, n)| **n);
    let dirs: Vec<String> = set
        .iter()
        .take(CYCLE_DIRS)
        .map(|d| format!("`{d}`"))
        .collect();
    let more = set.len().saturating_sub(CYCLE_DIRS);
    let more = if more > 0 {
        format!(" and {more} more")
    } else {
        String::new()
    };
    let weakest: Vec<String> = inner.into_iter().take(CYCLE_EDGES).map(edge_line).collect();
    format!(
        "{} directories: {}{more}; its weakest edges: {}",
        set.len(),
        dirs.join(", "),
        weakest.join("; ")
    )
}

/// The architecture dimension's graph text.
#[must_use]
pub fn text(w: &Whole, audited: &Audited) -> String {
    let calls = match calls_of(w) {
        Ok(c) => c,
        Err(line) => return line,
    };
    let edges = edges(w, audited);
    let dirs: BTreeSet<&String> = edges.keys().flat_map(|(a, b)| [a, b]).collect();
    let mut by_count: Vec<(&(String, String), &u64)> = edges.iter().collect();
    by_count.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
    let lines: Vec<String> = by_count.into_iter().map(edge_line).collect();
    let cycles = cycles(&edges);
    let cycle_lines: Vec<String> = cycles.iter().map(|c| cycle_line(c, &edges)).collect();
    let mut out = format!(
        "{}Calls between the audited directories (test files aside, calls within one directory \
         aside): {} edge(s) over {} directories, the most calls first:\n{}",
        gaps(w, calls, false),
        edges.len(),
        dirs.len(),
        listed(&lines, EDGES_MAX)
    );
    if cycles.is_empty() {
        out.push_str("Cycles among directories: none.\n");
    } else {
        out.push_str(&format!(
            "Cycles among directories: {} set(s) of directories each reaching every other:\n{}",
            cycles.len(),
            listed(&cycle_lines, CYCLES_MAX)
        ));
    }
    out
}
