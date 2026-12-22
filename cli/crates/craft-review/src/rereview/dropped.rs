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

/// The open findings of an earlier round a run names without judging — one a `fresh` run set
/// aside, or one a rewrite of the branch left off `HEAD`'s history: the round that holds them and
/// those at Medium or above, by name.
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
    /// The summary that round itself was still keeping, of an earlier round it named without
    /// judging: the names travel until a finished round has named them (realm @nick/craft, node
    /// #1059). Absent when it kept none, and in a summary written before it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub earlier: Option<Box<NotCarried>>,
}

/// Whether `severity` is Medium or above.
#[must_use]
pub fn severe(severity: &str) -> bool {
    matches!(
        severity.to_lowercase().as_str(),
        "critical" | "high" | "medium"
    )
}

/// The open findings a `fresh` run of `key` sets aside: those of the newest round under `runs` on
/// `cwd`'s history, named and as their rows; with no round of the branch on the history, those of
/// the newest one off it, named only (realm @nick/craft, node #1059). `None` when that round holds
/// none, or there is no round.
pub(super) fn of(runs: &Path, cwd: &Path, key: Key<'_>) -> Option<(NotCarried, Vec<LedgerRow>)> {
    match chain::newest(runs, cwd, key) {
        Some(prior) => named(&prior),
        None => off_history(runs, cwd, key).map(|n| (n, Vec::new())),
    }
}

/// The open findings of the newest round of `key` under `runs` off `cwd`'s history, named only:
/// a run whose branch was rewritten under its chain neither judges nor carries them (realm
/// @nick/craft, node #1059). `None` when it holds none, or there is no such round.
pub(super) fn off_history(runs: &Path, cwd: &Path, key: Key<'_>) -> Option<NotCarried> {
    named(&chain::newest_off_history(runs, cwd, key)?).map(|(n, _)| n)
}

/// The open findings of `prior`, named and as their rows, with the summary `prior` itself kept of
/// an earlier round as their `earlier`; with none open, that summary alone and no rows — an
/// unfinished round or a restart marker that kept names (realm @nick/craft, node #1059). `None`
/// when it holds neither.
fn named(prior: &chain::Prior) -> Option<(NotCarried, Vec<LedgerRow>)> {
    let kept = prior.record.not_carried.clone();
    let open: Vec<&LedgerRow> = prior
        .record
        .ledger
        .iter()
        .filter(|r| r.disposition == "open")
        .collect();
    if open.is_empty() {
        return kept.map(|n| (n, Vec::new()));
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
        earlier: kept.map(Box::new),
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
            row("open-medium", "open", "Medium"),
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
        assert_eq!(named.open, 3);
        let severe: Vec<&str> = named.severe.iter().map(|u| u.title.as_str()).collect();
        assert_eq!(severe, ["open-high", "open-medium"]);
        let titles: Vec<&str> = rows.iter().map(|r| r.title.as_str()).collect();
        assert_eq!(titles, ["open-high", "open-medium", "open-low"]);
    }

    /// With no round of the branch on the history, a `fresh` run names the newest one off it,
    /// keeping none of its rows; with one on the history — open findings or none —, that one.
    #[test]
    fn dropped_of_names_the_round_off_the_history_only_when_none_is_on_it() {
        let repo = tempfile::tempdir().unwrap();
        let runs = tempfile::tempdir().unwrap();
        git(repo.path(), &["init", "-q", "-b", "main"]);
        std::fs::write(repo.path().join("a.rs"), "fn f() {}\n").unwrap();
        git(repo.path(), &["add", "."]);
        git(repo.path(), &["commit", "-qm", "init"]);
        let old = git(repo.path(), &["rev-parse", "HEAD"]);
        let common = crate::git::common_dir(repo.path()).unwrap();
        let open = LedgerRow {
            file: "a.rs".into(),
            line: 1,
            severity: "High".into(),
            disposition: "open".into(),
            title: "open-high".into(),
            ..LedgerRow::default()
        };
        let r1 = runs.path().join("r1");
        std::fs::create_dir(&r1).unwrap();
        let rec = chain::RoundRecord {
            started_at_ms: 10,
            ..chain::record(&common, "main", &old, 1, vec![open])
        };
        chain::file_record(&r1, &rec).unwrap();
        git(repo.path(), &["commit", "--amend", "-qm", "rewritten"]);
        let key = Key {
            repo: &common,
            branch: "main",
            scope: "",
        };
        let (named, rows) = of(runs.path(), repo.path(), key).unwrap();
        assert_eq!(
            (named.round, named.head.as_str(), named.open),
            (1, old.as_str(), 1)
        );
        assert!(rows.is_empty(), "named only: {rows:?}");
        let head = git(repo.path(), &["rev-parse", "HEAD"]);
        let r2 = runs.path().join("r2");
        std::fs::create_dir(&r2).unwrap();
        let clean = chain::RoundRecord {
            started_at_ms: 5,
            ..chain::record(&common, "main", &head, 1, Vec::new())
        };
        chain::file_record(&r2, &clean).unwrap();
        assert!(
            of(runs.path(), repo.path(), key).is_none(),
            "a round on the history with nothing open names nothing, however new one off it is"
        );
    }
}
