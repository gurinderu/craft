//! The findings of the branch's newest round a run started `fresh` does not carry, or of the newest
//! round a rewrite of the branch left off `HEAD`'s history: named in its report and record, so a
//! round that judged none of them does not read as though it had (realm @nick/craft, nodes #982,
//! #1059).

use std::collections::BTreeSet;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::chain::{self, Key, Last, RoundRecord};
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
    /// The next round the run names, which it judges no more than this one; the names travel, in
    /// an INCOMPLETE round's link or a restart marker, until a finished round has named them
    /// (realm @nick/craft, node #1059). Absent when there is none, and in a summary written before
    /// it.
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

/// What a run of `key` that starts a new chain names, of the round the chain last left under `runs`
/// ([`chain::last`]), and the rows it keeps of it: that round's open ones when it is on `cwd`'s
/// history, none when it is off it, named only (realm @nick/craft, node #1059). `None` when nothing
/// is open.
pub(super) fn of(runs: &Path, cwd: &Path, key: Key<'_>) -> Option<(NotCarried, Vec<LedgerRow>)> {
    let last = chain::last(runs, cwd, key)?;
    let rows = match &last {
        Last::On(prior) => open(&prior.record).cloned().collect(),
        Last::Off(_) => Vec::new(),
    };
    names(&last.rounds(), None).map(|n| (n, rows))
}

/// What a run of `key` building on `prior` names beside it: what `prior` kept, and, when the run
/// joined it past a restart marker, what a run starting a new chain there would name (realm
/// @nick/craft, node #1059).
pub(super) fn beside(
    runs: &Path,
    cwd: &Path,
    key: Key<'_>,
    prior: &chain::Prior,
) -> Option<NotCarried> {
    let mut rounds = vec![prior.clone()];
    if prior.joined {
        let last = chain::last(runs, cwd, key);
        rounds.extend(last.into_iter().flat_map(Last::rounds));
    }
    names(&rounds, Some(&prior.dir))
}

/// The open findings of each of `rounds` and, after its own, of those it kept the names of: each
/// round once, by its run directory, and `judged`, whose findings the run judges, not at all; each
/// the `earlier` of the one before it. Whether another run has named or judged a round is not
/// asked: that may have been of code `HEAD` no longer has (realm @nick/craft, node #1059). `None`
/// when none has any open.
fn names(rounds: &[chain::Prior], judged: Option<&Path>) -> Option<NotCarried> {
    let mut seen: BTreeSet<String> = judged.iter().map(|d| d.display().to_string()).collect();
    let mut all = Vec::new();
    for round in rounds {
        let own = summary(round.dir.display().to_string(), &round.record);
        let kept = listed(round.record.not_carried.clone()).map(present);
        all.extend(std::iter::once(own).chain(kept));
    }
    all.retain(|n| seen.insert(n.run.clone()) && n.open > 0);
    all.into_iter().rev().fold(None, |earlier, n| {
        Some(NotCarried {
            earlier: earlier.map(Box::new),
            ..n
        })
    })
}

/// `kept` as its round's own record has it now — a run resumed since may have closed or found more
/// —, or as it was kept when that record cannot be read or is of another head.
fn present(kept: NotCarried) -> NotCarried {
    match chain::read_record(Path::new(&kept.run)) {
        Some(record) if record.head == kept.head => summary(kept.run, &record),
        _ => kept,
    }
}

/// The open rows of `record`.
fn open(record: &RoundRecord) -> impl Iterator<Item = &LedgerRow> {
    record.ledger.iter().filter(|r| r.disposition == "open")
}

/// The open findings of the round `record` in `run`.
fn summary(run: String, record: &RoundRecord) -> NotCarried {
    NotCarried {
        run,
        round: record.round,
        head: record.head.clone(),
        open: open(record).count(),
        severe: open(record)
            .filter(|r| severe(&r.severity))
            .map(Unread::of)
            .collect(),
        earlier: None,
    }
}

/// The summaries of `n`, outermost first, each without its `earlier`.
fn listed(n: Option<NotCarried>) -> impl Iterator<Item = NotCarried> {
    let mut next = n;
    std::iter::from_fn(move || {
        let mut n = next.take()?;
        next = n.earlier.take().map(|e| *e);
        Some(n)
    })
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

    /// The record of a round at `head` with `open` open findings, keeping the names `kept`.
    fn round(head: &str, open: usize, kept: Option<NotCarried>) -> RoundRecord {
        let row = LedgerRow {
            severity: "High".into(),
            disposition: "open".into(),
            ..LedgerRow::default()
        };
        RoundRecord {
            not_carried: kept,
            ..chain::record("/r", "main", head, 1, vec![row; open])
        }
    }

    /// A summary of the round in `run` at head `h` with `open` findings, then `earlier`.
    fn kept(run: &str, open: usize, earlier: Option<NotCarried>) -> NotCarried {
        NotCarried {
            earlier: earlier.map(Box::new),
            ..summary(run.into(), &round("h", open, None))
        }
    }

    fn prior(run: &str, record: RoundRecord) -> chain::Prior {
        chain::Prior {
            dir: run.into(),
            record,
            joined: false,
            asked_from: None,
        }
    }

    /// The run directories and counts named, outermost first.
    fn shown(n: Option<NotCarried>) -> Vec<(String, usize)> {
        listed(n).map(|n| (n.run, n.open)).collect()
    }

    fn all(named: &[(&str, usize)]) -> Vec<(String, usize)> {
        named.iter().map(|(r, n)| ((*r).to_owned(), *n)).collect()
    }

    /// Each round's own findings, then what it kept, a round once, where it first stands, and one
    /// with nothing open or judged by the run nowhere, whoever kept it.
    #[test]
    fn each_round_is_named_once_after_those_before_it_and_not_with_nothing_open() {
        let marker = kept("/a", 1, Some(kept("/clean", 2, Some(kept("/b", 3, None)))));
        let rounds = [
            prior("/late", round("h", 4, Some(kept("/k", 5, None)))),
            prior("/clean", round("h", 0, Some(kept("/a", 1, None)))),
            prior("/marker", round("h", 0, Some(marker))),
        ];
        assert_eq!(
            shown(names(&rounds, None)),
            all(&[("/late", 4), ("/k", 5), ("/a", 1), ("/b", 3)])
        );
        assert_eq!(
            shown(names(&rounds, Some(Path::new("/a")))),
            all(&[("/late", 4), ("/k", 5), ("/b", 3)])
        );
        assert_eq!(names(&[prior("/c", round("h", 0, None))], None), None);
    }

    /// A kept round is named as its own record has it now, and as it was kept when that record is
    /// of another head or cannot be read.
    #[test]
    fn a_kept_round_is_read_again_from_its_own_record() {
        let dir = tempfile::tempdir().unwrap();
        let run = dir.path().display().to_string();
        let marker = [prior("/m", round("h", 0, Some(kept(&run, 2, None))))];
        let shown = || shown(names(&marker, None));
        assert_eq!(shown(), all(&[(&run, 2)]), "no record");
        for (head, open, named) in [("h", 3, 3), ("other", 3, 2), ("h", 0, 0)] {
            chain::file_record(dir.path(), &round(head, open, None)).unwrap();
            let want = all(&[(run.as_str(), named)][..usize::from(named > 0)]);
            assert_eq!(shown(), want, "{open} open at {head}");
            let severe = names(&marker, None).map_or(0, |n| n.severe.len());
            assert_eq!(severe, named, "{open} open at {head}");
        }
        std::fs::write(chain::record_path(dir.path()), "{").unwrap();
        assert_eq!(shown(), all(&[(&run, 2)]), "an unreadable one");
    }
}
