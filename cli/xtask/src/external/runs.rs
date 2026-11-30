//! The run-store side of matching: which review runs belong to the PR, and which of them covered a file. The store
//! is shared by every repository, so a run is the PR's only when its `project` (the main checkout root, as the store
//! keys it) is a checkout of the PR's repository and it is on the PR's branch or at one of its commits — as prior
//! rounds are keyed. Every review run counts, whichever driver ran it.

use std::collections::BTreeSet;

use craft_store::js::{Js, Obj};
use regex::Regex;

use super::github::PrView;
use super::text::run_time;

/// A ledger row with every field present.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Row {
    pub fp: String,
    pub file: String,
    pub line: Option<f64>,
    pub symbol: String,
    pub severity: String,
    pub tier: String,
    pub disposition: String,
    pub title: String,
    pub why: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub ts: String,
    pub head: Option<String>,
    pub at: f64,
    /// The head's place among the PR's commits, -1 when it is none of them.
    pub h_idx: i64,
    pub ledger: Vec<Row>,
    pub scope: String,
    pub dead: bool,
    pub delta: bool,
    pub uncovered: Vec<Js>,
    pub verdict: Option<Js>,
}

/// `str(v)`: the text, '' for anything else.
pub fn str_of(o: &Obj, k: &str) -> String {
    o.get(k).and_then(Js::as_str).unwrap_or_default().to_owned()
}

/// The GitHub `owner/name`s a `git remote -v` output names, lower-cased: https, ssh and scp-style URLs.
pub fn remote_repos(remote_v: &str) -> BTreeSet<String> {
    let Ok(re) =
        Regex::new(r"(?m)github\.com[:/]+([A-Za-z0-9_.-]+)/([A-Za-z0-9_.-]+?)(?:\.git)?(?:\s|$)")
    else {
        return BTreeSet::new();
    };
    re.captures_iter(remote_v)
        .filter_map(|m| {
            Some(format!("{}/{}", m.get(1)?.as_str(), m.get(2)?.as_str()).to_lowercase())
        })
        .collect()
}

/// The record projects that are checkouts of `repo` (`owner/name`), by what each project's git remotes name, in the
/// order the records name them.
pub fn projects_of(
    records: &[Obj],
    repo: &str,
    remotes_of: &dyn Fn(&str) -> String,
) -> Vec<String> {
    let mut dirs: Vec<String> = Vec::new();
    for d in records
        .iter()
        .map(|r| str_of(r, "project"))
        .filter(|d| !d.is_empty())
    {
        if !dirs.contains(&d) {
            dirs.push(d);
        }
    }
    let repo = repo.to_lowercase();
    dirs.into_iter()
        .filter(|d| remote_repos(&remotes_of(d)).contains(&repo))
        .collect()
}

fn row(l: &Js) -> Row {
    let empty = Obj::new();
    let o = l.as_obj().unwrap_or(&empty);
    Row {
        fp: str_of(o, "fp"),
        file: str_of(o, "file"),
        line: o.get("line").and_then(Js::as_num),
        symbol: str_of(o, "symbol"),
        severity: str_of(o, "severity"),
        tier: str_of(o, "tier"),
        disposition: str_of(o, "disposition"),
        title: str_of(o, "title"),
        why: str_of(o, "why"),
    }
}

/// A run whose lenses did not all report: recovered after it died (`partial`), its verdict `INCOMPLETE`, or a phase
/// or lens named in `notRun`. Its silence about a file says nothing.
fn is_dead(r: &Obj) -> bool {
    matches!(r.get("partial"), Some(Js::Bool(true)))
        || str_of(r, "verdict").starts_with("INCOMPLETE")
        || r.get("notRun")
            .and_then(Js::as_arr)
            .is_some_and(|a| !a.is_empty())
}

fn is_pr_run(r: &Obj, pr: &PrView, projects: &[String]) -> bool {
    let name = str_of(r, "name");
    (name == "review" || name == "cli-review")
        && r.get("ts").is_some_and(Js::is_string)
        && projects.contains(&str_of(r, "project"))
        && (r.get("branch").and_then(Js::as_str) == Some(pr.head_ref.as_str())
            || pr.commits.contains(&str_of(r, "head")))
}

/// The PR's review runs, oldest first, followed by those without a parseable time in input order.
pub fn branch_runs(records: &[Obj], pr: &PrView, projects: &[String]) -> Vec<Run> {
    // The last of a repeated commit, as a `Map` built from the list keeps it.
    let index = |head: &str| {
        pr.commits
            .iter()
            .rposition(|c| c == head)
            .and_then(|i| i64::try_from(i).ok())
    };
    let mut runs: Vec<Run> = records
        .iter()
        .filter(|r| is_pr_run(r, pr, projects))
        .map(|r| {
            let ts = str_of(r, "ts");
            let head = Some(str_of(r, "head")).filter(|h| !h.is_empty());
            let ledger = r.get("ledger").and_then(Js::as_arr).unwrap_or_default();
            let path = str_of(r, "path");
            let scope = path.trim_end_matches('/');
            Run {
                at: run_time(&ts),
                h_idx: index(head.as_deref().unwrap_or_default()).unwrap_or(-1),
                ts,
                head,
                ledger: ledger
                    .iter()
                    .filter(|l| matches!(l, Js::Obj(_) | Js::Arr(_)))
                    .map(row)
                    .collect(),
                scope: if scope == "." {
                    String::new()
                } else {
                    scope.to_owned()
                },
                dead: is_dead(r),
                delta: r.get("lensScope").and_then(Js::as_str) == Some("delta"),
                uncovered: r
                    .get("uncoveredFiles")
                    .and_then(Js::as_arr)
                    .unwrap_or_default()
                    .to_vec(),
                verdict: r.get("verdict").cloned(),
            }
        })
        .collect();
    runs.sort_by(|a, b| {
        a.at.partial_cmp(&b.at)
            .unwrap_or_else(|| a.at.is_nan().cmp(&b.at.is_nan()))
    });
    runs
}

mod scope;

#[cfg(test)]
pub use scope::in_pathspec;
pub use scope::reviewed;

#[cfg(test)]
mod tests;
