//! The rounds a store walk sees, kept for pairing siblings.

use std::collections::BTreeMap;

use craft_store::js::{Js, Obj};
use serde_json::Value;

use super::Candidate;

/// The rounds the store walk saw, kept for pairing siblings: the chained ones as candidates, and
/// every round's live ledger rows by its project, branch and run directory's name, each with the
/// directory it names in full, which a sibling names as its prior — the name alone may be another
/// project's run, or another directory of the same name.
#[derive(Default)]
pub(in crate::runs::pairs) struct Seen {
    pub(super) cands: Vec<Candidate>,
    pub(super) by_run: BTreeMap<(String, String, String), Vec<Run>>,
}

/// A round's run directory in full and its live ledger rows.
type Run = (String, Vec<Value>);

impl Seen {
    /// The live ledger rows of the round `prior` names, of `project` and `branch`: the run of that
    /// very directory when `prior` is absolute, else the one run of its name; `None` when none is
    /// in the store, or the name alone is ambiguous.
    pub(super) fn prior_rows(
        &self,
        project: &str,
        branch: &str,
        prior: &str,
    ) -> Option<&Vec<Value>> {
        let runs = self
            .by_run
            .get(&(project.to_owned(), branch.to_owned(), run_name(prior)))?;
        if prior.starts_with('/') {
            let want = canonical(prior);
            return runs
                .iter()
                .find(|(dir, _)| *dir == want)
                .map(|(_, rows)| rows);
        }
        match runs.as_slice() {
            [(_, rows)] => Some(rows),
            _ => None,
        }
    }
}

/// What a later round's `prior` groups siblings by: the directory itself when it is absolute, so
/// two rounds chained from different directories of one name are no siblings; else its name.
fn prior_key(prior: &str) -> String {
    if prior.starts_with('/') {
        canonical(prior)
    } else {
        run_name(prior)
    }
}

/// An absolute run directory as one path names it however it was spelled: its links followed where
/// it still exists, else its `.` and `..` parts and its repeated or trailing separators read away.
fn canonical(dir: &str) -> String {
    if let Ok(real) = std::fs::canonicalize(dir) {
        return real.display().to_string();
    }
    let mut out = std::path::PathBuf::new();
    for part in std::path::Path::new(dir).components() {
        match part {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                out.pop();
            }
            other @ (std::path::Component::Prefix(_)
            | std::path::Component::RootDir
            | std::path::Component::Normal(_)) => out.push(other),
        }
    }
    out.display().to_string()
}

/// A run directory by its own name: the record's `cliRun` and a later round's `priorRun` name one
/// directory, one written absolute and the other as its runs directory was given.
fn run_name(dir: &str) -> String {
    dir.trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .to_owned()
}

fn field(r: &Obj, k: &str) -> String {
    r.text_units(k).to_utf8_lossy()
}

/// `r`'s ledger rows that are no tombstone; `None` when it has no ledger that reads.
fn live_rows(r: &Obj) -> Option<Vec<Value>> {
    let ledger: Value = serde_json::from_str(&r.get("ledger")?.compact()).ok()?;
    let rows = ledger.as_array()?.iter();
    Some(
        rows.filter(|row| row.get("disposition").and_then(Value::as_str) != Some("closed"))
            .cloned()
            .collect(),
    )
}

impl Seen {
    /// Keeps the round record `r`, filed as `id`.
    pub(in crate::runs::pairs) fn see(&mut self, id: &str, r: &Obj) {
        let Some(rows) = live_rows(r) else { return };
        let project = r
            .get("project")
            .map_or_else(String::new, |p| p.to_js_text().to_utf8_lossy());
        let dir = field(r, "cliRun");
        let run = run_name(&dir);
        if !run.is_empty() {
            let at = (project.clone(), field(r, "branch"), run);
            let dir = canonical(&dir);
            let runs = self.by_run.entry(at).or_default();
            runs.retain(|(d, _)| *d != dir);
            runs.push((dir, rows.clone()));
        }
        let Some(re) = r.get("reReview").and_then(Js::as_obj) else {
            return;
        };
        let prior = re.get("priorRun").and_then(Js::as_str).unwrap_or_default();
        let head = field(r, "head");
        if prior.is_empty() || head.is_empty() || !re.get("chained").is_some_and(Js::truthy) {
            return;
        }
        self.cands.push(Candidate {
            id: id.to_owned(),
            key: (project, field(r, "branch"), head, prior_key(prior)),
            prior: prior.to_owned(),
            prior_round: re.get("priorRound").cloned().unwrap_or(Js::Null),
            ts: r.get("ts").cloned().unwrap_or(Js::Null),
            rows,
        });
    }
}
