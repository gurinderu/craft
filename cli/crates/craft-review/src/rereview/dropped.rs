//! The findings of the branch's newest round a run started `fresh` does not carry, or of the newest
//! round a rewrite of the branch left off `HEAD`'s history: named in its report and record, so a
//! round that judged none of them does not read as though it had (realm @nick/craft, nodes #982,
//! #1059).

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::chain::{self, Key};
use crate::ledger::LedgerRow;

/// A finding a report names without having judged it: its site and what it says.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Unread {
    pub severity: String,
    pub file: String,
    pub line: i64,
    pub title: String,
}

impl Unread {
    #[must_use]
    pub fn of(row: &LedgerRow) -> Self {
        Self {
            severity: row.severity.clone(),
            file: row.file.clone(),
            line: row.line,
            title: row.title.clone(),
        }
    }
}

/// The open findings a `fresh` run left behind: the round that holds them and those at Medium or
/// above, by name.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NotCarried {
    /// The run directory of that round.
    pub run: String,
    pub round: u32,
    pub head: String,
    /// How many of its findings were open.
    pub open: usize,
    /// Those at Medium or above.
    pub severe: Vec<Unread>,
}

/// Whether `severity` is Medium or above.
#[must_use]
pub fn severe(severity: &str) -> bool {
    matches!(
        severity.to_lowercase().as_str(),
        "critical" | "high" | "medium"
    )
}

/// The open findings of the newest round of `key` under `runs` on `cwd`'s history, named and as
/// their rows; `None` when it holds none, or there is no such round.
pub(super) fn of(runs: &Path, cwd: &Path, key: Key<'_>) -> Option<(NotCarried, Vec<LedgerRow>)> {
    named(&chain::newest(runs, cwd, key)?)
}

/// The open findings of the newest round of `key` under `runs` off `cwd`'s history, named only:
/// a run whose branch was rewritten under its chain neither judges nor carries them (realm
/// @nick/craft, node #1059). `None` when it holds none, or there is no such round.
pub(super) fn off_history(runs: &Path, cwd: &Path, key: Key<'_>) -> Option<NotCarried> {
    named(&chain::newest_off_history(runs, cwd, key)?).map(|(n, _)| n)
}

/// The open findings of `prior`, named and as their rows; `None` when it holds none.
fn named(prior: &chain::Prior) -> Option<(NotCarried, Vec<LedgerRow>)> {
    let open: Vec<&LedgerRow> = prior
        .record
        .ledger
        .iter()
        .filter(|r| r.disposition == "open")
        .collect();
    if open.is_empty() {
        return None;
    }
    let named = NotCarried {
        run: prior.dir.display().to_string(),
        round: prior.record.round,
        head: prior.record.head.clone(),
        open: open.len(),
        severe: open
            .iter()
            .filter(|r| severe(&r.severity))
            .copied()
            .map(Unread::of)
            .collect(),
    };
    Some((named, open.into_iter().cloned().collect()))
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::process::Command;

    use super::*;

    fn git(dir: &Path, args: &[&str]) -> String {
        let out = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@example.com")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@example.com")
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}");
        String::from_utf8(out.stdout).unwrap().trim().to_owned()
    }

    #[test]
    fn dropped_of_counts_only_open_dispositions() {
        let repo = tempfile::tempdir().unwrap();
        let runs = tempfile::tempdir().unwrap();
        git(repo.path(), &["init", "-q", "-b", "main"]);
        std::fs::write(repo.path().join("a.rs"), "fn f() {}\n").unwrap();
        git(repo.path(), &["add", "."]);
        git(repo.path(), &["commit", "-qm", "init"]);
        let head = git(repo.path(), &["rev-parse", "HEAD"]);
        let common = crate::git::common_dir(repo.path()).unwrap();
        let row = |title: &str, disposition: &str, severity: &str| LedgerRow {
            file: "a.rs".into(),
            line: 1,
            severity: severity.into(),
            tier: "confirmed".into(),
            disposition: disposition.into(),
            title: title.into(),
            ..LedgerRow::default()
        };
        let ledger = vec![
            row("open-high", "open", "High"),
            row("open-low", "open", "Low"),
            row("closed", "closed", "High"),
            row("rejected", "rejected", "High"),
            row("justified", "justified", "High"),
            row("deferred", "deferred", "Medium"),
            row("covered", "covered", "High"),
        ];
        let r1 = runs.path().join("r1");
        std::fs::create_dir(&r1).unwrap();
        chain::file_record(&r1, &chain::record(&common, "main", &head, 1, ledger)).unwrap();
        let key = Key {
            repo: &common,
            branch: "main",
            scope: "",
        };
        let (named, rows) = of(runs.path(), repo.path(), key).unwrap();
        assert_eq!(named.open, 2);
        assert_eq!(named.severe.len(), 1);
        assert_eq!(named.severe[0].title, "open-high");
        let titles: Vec<&str> = rows.iter().map(|r| r.title.as_str()).collect();
        assert_eq!(titles, ["open-high", "open-low"]);
    }
}
