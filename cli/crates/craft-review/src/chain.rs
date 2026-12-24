//! The chain of a branch's review rounds: each finished run files a
//! small round record, `round.json`, beside its state — the repository and branch it reviewed, the
//! head it read, its round and its ledger — and a later run of the same branch builds on the newest
//! one whose head is still on its history, as `findPriorRound` in the retired JavaScript writer picked a
//! round from the run store. The binary reads its own records, so no ledger crosses a model.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::git;
use crate::ledger::LedgerRow;

pub mod cover;
pub mod depth;
pub(crate) mod rebase;

pub use cover::Covered;
pub use depth::Depth;
pub use rebase::Rebased;

/// The round record's format; a record of another format is not read as a round.
const ROUND_VERSION: u32 = 1;
/// The format of an incomplete round's record: a binary that knows only [`ROUND_VERSION`] skips
/// it, as it skips any version it does not know, and builds on an older round rather than read it
/// as a finished round that closed what it judged (realm @nick/craft, node #982). This binary
/// reads both.
const INCOMPLETE_VERSION: u32 = 2;

/// The round record of a finished run.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoundRecord {
    pub version: u32,
    /// The repository's shared git directory ([`git::common_dir`]).
    pub repo: String,
    pub branch: String,
    /// The commit `HEAD` named when the run started.
    pub head: String,
    pub round: u32,
    /// When the run finished, in milliseconds since the epoch.
    pub finished_at_ms: u64,
    /// When the run started, in milliseconds since the epoch: the record of the run started last
    /// is the newest, however late a resume filed an earlier one ([`RoundRecord::order`]). Absent,
    /// 0, in a record written before it.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub started_at_ms: u64,
    pub ledger: Vec<LedgerRow>,
    /// A chain started afresh here with nothing to build on: a run started `fresh` that its red gate
    /// ended before any lens. The next run of the branch starts a new chain rather than resume the
    /// one `fresh` set aside. Absent in a record written before it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub restart: bool,
    /// The directory of the change the round reviewed (`path`): a round of one scope builds only
    /// on a round of the same, so one crate's ledger never stands for another's. Empty, the whole
    /// change, as a record written before it reads.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub scope: String,
    /// The run ended INCOMPLETE — stopped before its verdict, or finished with an INCOMPLETE
    /// verdict (for example a lens or verifier that never returned) — and left this link with what
    /// it had, so the next round builds on it rather than on an older one and closes no prior
    /// findings (realm @nick/craft, nodes #982, #993). Absent, false, in a complete run's record
    /// and one written before it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub incomplete: bool,
    /// In an incomplete round's record, the commit its lenses read from: the next round reads
    /// again from here. Empty when it read the whole branch, or in a complete run's record.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub from: String,
    /// The commit the next round's carry-checks compare against, when not where it reads from: in
    /// an incomplete re-scan's record, the prior commit when [`Self::from`] is empty or narrower
    /// than the prior round's base; in a finished run's, the one a carry-check that gave no answer
    /// was asked of. Empty otherwise.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub carry_from: String,
    /// What the round's lenses read ([`crate::read`]), which a later round's shadow compares its
    /// own reads with. Absent in a record written before it, which reads as a round that filed
    /// none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read: Option<crate::read::Read>,
    /// In a finished run's incomplete record, what each lens has read completely of the range, and
    /// through which commit, so the next round need not read it again ([`crate::narrow`]; realm
    /// @nick/craft, node #1058). Absent otherwise, and in a record written before it: the next
    /// round reads the whole range.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) lens_reads: Option<crate::narrow::LensReads>,
    /// What the chain's rounds covered up to this one, which a run nothing changed before inherits
    /// the verdict by; in an incomplete round's record, what those before it did. Absent in a
    /// record written before it, whose verdict no run inherits (realm @nick/craft, node #1054).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub covered: Option<Covered>,
    /// A whole re-read (`fullEvery`) is owed: the period fell on a round with nothing but a rebase
    /// to read, and no round since has read the whole diff to its end. Absent, false, otherwise,
    /// and in a record written before it (realm @nick/craft, node #1059).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub owed: bool,
    /// The open findings of an earlier round this run named and left no rows of, which the next
    /// run names again until a finished round has (realm @nick/craft, node #1059): in an
    /// incomplete round's record, those of a round left off `HEAD`'s history; in a restart
    /// marker's, all its run named. Absent otherwise, and in a record written before it; a binary
    /// that predates it ignores it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_carried: Option<crate::rereview::NotCarried>,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's skip_serializing_if passes a reference"
)]
const fn is_zero(n: &u64) -> bool {
    *n == 0
}

impl RoundRecord {
    /// Where the record stands in its chain: when its run started, or, in a record written before
    /// that was kept, when it finished.
    #[must_use]
    pub const fn order(&self) -> u64 {
        if self.started_at_ms > 0 {
            self.started_at_ms
        } else {
            self.finished_at_ms
        }
    }
}

/// The record of the run in `dir`.
#[must_use]
pub fn record_path(dir: &Path) -> PathBuf {
    dir.join("round.json")
}

/// Milliseconds since the epoch, 0 when the clock is before it.
#[must_use]
pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or_default(|d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// The prior round a run builds on: where its run is and what it recorded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prior {
    pub dir: PathBuf,
    pub record: RoundRecord,
    /// Found by a `fresh` delta whose base is the head of a round of this branch: the run continues
    /// the branch's chain from this, its newest round, rather than start its own.
    pub joined: bool,
    /// That delta's base, when it is not this round's head: an earlier round's, from which the run
    /// reads, so nothing it asked to read is left out.
    pub asked_from: Option<String>,
}

/// Why a run starts a chain of its own instead of building on a prior round.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unchained {
    /// The caller asked for a new chain.
    Fresh,
    /// `HEAD` is on no branch (detached) and no pull request named one, so there is no chain to
    /// key it on.
    NoBranch,
    /// No round of this branch is on `HEAD`'s history, and none is off it but restart markers:
    /// there is nothing to build on and nothing to name.
    NoPriorRound,
    /// This branch has a round off `HEAD`'s history, and none on it or a restart marker for its
    /// newest there whose run could not see that round: the branch was rewritten under its chain,
    /// or `HEAD` is behind that round's head ([`last`]; realm @nick/craft, node #1059). That round
    /// need not be the branch's newest: one started before the marker's run may be filed after it.
    OffHistory,
    /// The newest round restarted the chain with no base (a fresh run its red gate ended), and no
    /// round off `HEAD`'s history was filed since that run started.
    Restarted,
    /// A parent engine launched the run (`--nested`), as `selectPriorRounds` keeps a nested run
    /// out of the chain: it neither builds on a round nor files one.
    Nested,
}

impl Unchained {
    /// The reason as the report and the record name it.
    #[must_use]
    pub fn reason(self) -> &'static str {
        match self {
            Self::Fresh => "fresh: a new chain was asked for",
            Self::NoBranch => {
                "no branch (a detached HEAD) and no pull request named one: findings do not carry to a later run; name its pull request (`pr=`) or check out a branch to chain review rounds"
            }
            Self::NoPriorRound => "no earlier round of this branch is on HEAD's history",
            Self::OffHistory => {
                "this branch has an earlier round whose head is not on HEAD's history (a rebase, a force-push, a reused branch name, or a HEAD checked out behind it) and none on it to build on: this run started a new chain, and any open findings of that round were not judged here"
            }
            Self::Restarted => {
                "the newest round of this branch started a new chain (fresh) and its gate was red: nothing to build on"
            }
            Self::Nested => {
                "nested: a parent engine launched this run, which builds on no round and files none"
            }
        }
    }
}

/// The round record in `dir`, when it is one of this format.
pub(crate) fn read_record(dir: &Path) -> Option<RoundRecord> {
    let text = std::fs::read_to_string(record_path(dir)).ok()?;
    serde_json::from_str::<RoundRecord>(&text)
        .ok()
        .filter(|r| [ROUND_VERSION, INCOMPLETE_VERSION].contains(&r.version))
}

/// The chain a round belongs to: its repository, its branch and the scope it reviewed (`""`, the
/// whole change).
#[derive(Debug, Clone, Copy)]
pub struct Key<'a> {
    pub repo: &'a str,
    pub branch: &'a str,
    pub scope: &'a str,
}

/// The newest round under `runs` of the chain `key` whose head is on the history of `cwd`'s
/// `HEAD`; a rebase or a force-push leaves an older chain behind.
#[must_use]
pub fn newest(runs: &Path, cwd: &Path, key: Key<'_>) -> Option<Prior> {
    newest_where(runs, cwd, key, |_| true)
}

/// The newest round of the chain `key` on `HEAD`'s history that `keep` keeps.
fn newest_where(
    runs: &Path,
    cwd: &Path,
    key: Key<'_>,
    keep: impl Fn(&RoundRecord) -> bool,
) -> Option<Prior> {
    newest_of(runs, key, |r| keep(r) && git::is_ancestor(cwd, &r.head))
}

/// The newest round under `runs` of the chain `key` whose head is off the history of `cwd`'s
/// `HEAD` — restart markers aside, as a `fresh` delta steps past them: its branch was rewritten (a
/// rebase, a force-push, a reused name) under its chain (realm @nick/craft, node #1059).
#[must_use]
pub fn newest_off_history(runs: &Path, cwd: &Path, key: Key<'_>) -> Option<Prior> {
    newest_of(runs, key, |r| off_history(cwd, r))
}

/// Whether `r` is a round, not a restart marker, whose head is off the history of `cwd`'s `HEAD`.
fn off_history(cwd: &Path, r: &RoundRecord) -> bool {
    !r.restart && !git::is_ancestor(cwd, &r.head)
}

/// The round a chain last left for a run, by where its head stands to `HEAD`.
pub(crate) enum Last {
    /// On `HEAD`'s history: a round to build on, or a restart marker.
    On(Box<Prior>),
    /// Off it: named, and built on only when it stands alone and the rewrite merely moved the
    /// commits it read ([`rebase`]). Newest first, never empty: with nothing on the history, the
    /// newest alone; past a restart marker there, every round its run could not see, then that
    /// marker, whose kept names are still to be named.
    Off(Vec<Prior>),
}

impl Last {
    /// Its rounds, in the order they are named.
    pub(crate) fn rounds(self) -> Vec<Prior> {
        match self {
            Self::On(prior) => vec![*prior],
            Self::Off(rounds) => rounds,
        }
    }
}

/// The round of the chain `key` under `runs` a run in `cwd` starts from: the newest one on `HEAD`'s
/// history, or the newest one off it when none is on it, or when the newest on it is a restart
/// marker, which reviewed nothing and names only the rounds filed before its run started: then every
/// one filed since, as none need have seen another, and after them the marker, for the names it
/// kept (realm @nick/craft, node #1059). A round on the history filed since a marker's run started,
/// though its own started before, stays hidden by that marker: only rounds off the history are
/// looked for past one.
pub(crate) fn last(runs: &Path, cwd: &Path, key: Key<'_>) -> Option<Last> {
    let on = newest(runs, cwd, key).map(Box::new);
    if on.as_ref().is_some_and(|p| !p.record.restart) {
        return on.map(Last::On);
    }
    let mut rounds = on.as_ref().map_or_else(
        || Vec::from_iter(newest_off_history(runs, cwd, key)),
        |marker| {
            let since = marker.record.order();
            rounds_of(runs, key, |r| {
                r.finished_at_ms > since && off_history(cwd, r)
            })
        },
    );
    if rounds.is_empty() {
        return on.map(Last::On);
    }
    rounds.extend(on.map(|marker| *marker));
    Some(Last::Off(rounds))
}

/// The newest round under `runs` of the chain `key` that `keep` keeps.
fn newest_of(runs: &Path, key: Key<'_>, keep: impl Fn(&RoundRecord) -> bool) -> Option<Prior> {
    rounds_of(runs, key, keep).into_iter().next()
}

/// Every round under `runs` of the chain `key` that `keep` keeps, newest first.
fn rounds_of(runs: &Path, key: Key<'_>, keep: impl Fn(&RoundRecord) -> bool) -> Vec<Prior> {
    let mut rounds: Vec<Prior> = std::fs::read_dir(runs)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter_map(|dir| Some((read_record(&dir)?, dir)))
        .filter(|(r, _)| r.repo == key.repo && r.branch == key.branch && r.scope == key.scope)
        .filter(|(r, _)| keep(r))
        .map(|(record, dir)| Prior {
            dir,
            record,
            joined: false,
            asked_from: None,
        })
        .collect();
    rounds.sort_by_key(|p| std::cmp::Reverse(p.record.order()));
    rounds
}

/// The prior round of `cwd`'s branch under `runs`, or why there is none. A `fresh` run starts a
/// chain of its own — unless it is a delta whose base is the head of a round of this branch
/// (`delta_from`, that base as a commit): it continues the branch's chain from its newest round,
/// so the findings the chain left open are judged again rather than dropped, and reads from that
/// base when it is an earlier round's (realm @nick/craft, node #982).
///
/// # Errors
/// [`Unchained`] when `fresh` (and no round of the branch has the delta's base for its head), on a
/// detached `HEAD`, or when no round qualifies — [`Unchained::OffHistory`] when the round the
/// branch last left is off `HEAD`'s history ([`last`]).
pub fn locate(
    runs: &Path,
    cwd: &Path,
    (repo, branch, scope): (&str, Option<&str>, &str),
    fresh: bool,
    delta_from: Option<&str>,
) -> Result<Prior, Unchained> {
    let key = |branch| Key {
        repo,
        branch,
        scope,
    };
    if fresh {
        let (Some(branch), Some(from)) = (branch, delta_from.filter(|f| !f.is_empty())) else {
            return Err(Unchained::Fresh);
        };
        let anchored = |r: &RoundRecord| r.head == from && !r.restart;
        newest_where(runs, cwd, key(branch), anchored).ok_or(Unchained::Fresh)?;
        // The newest round that reviewed, past any marker a red-gated fresh run left after it:
        // the anchored round is one, so there always is one to continue.
        let newest = newest_where(runs, cwd, key(branch), |r| !r.restart);
        let newest = newest.ok_or(Unchained::Fresh)?;
        let asked_from = Some(from.to_owned()).filter(|f| *f != newest.record.head);
        return Ok(Prior {
            joined: true,
            asked_from,
            ..newest
        });
    }
    let branch = branch.ok_or(Unchained::NoBranch)?;
    match last(runs, cwd, key(branch)) {
        None => Err(Unchained::NoPriorRound),
        Some(Last::Off(_)) => Err(Unchained::OffHistory),
        Some(Last::On(prior)) if prior.record.restart => Err(Unchained::Restarted),
        Some(Last::On(prior)) => Ok(*prior),
    }
}

/// Whether round `round` of a chain reviews the whole diff again rather than the fix commits:
/// every `full_every`-th round, never when it is 0, as `shouldFullRescan`.
#[must_use]
pub fn periodic_rescan(round: u32, full_every: u32) -> bool {
    full_every >= 1 && round.is_multiple_of(full_every)
}

/// Monotonic counter so concurrent writers in one process never pick the same temporary name.
static TMP_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Best-effort parent directory fsync after an atomic rename so the directory entry reaches
/// stable storage.
#[cfg(unix)]
fn sync_dir(dir: &Path) {
    if let Ok(d) = std::fs::File::open(dir) {
        drop(d.sync_all());
    }
}

#[cfg(not(unix))]
const fn sync_dir(_dir: &Path) {}

/// Writes `body` to `path` atomically through a unique temporary file in `dir`, syncing it before
/// renaming over `path` and cleaning up the temporary file on error so lockless readers never
/// observe truncated JSON (realm @nick/craft, node #991).
fn atomic_write(dir: &Path, path: &Path, body: &[u8]) -> std::io::Result<()> {
    atomic_write_with(dir, path, body, |f, bytes| {
        use std::io::Write;
        f.write_all(bytes)
    })
}

/// [`atomic_write`] with an injectable write closure so tests can simulate a mid-write failure
/// before rename.
fn atomic_write_with(
    dir: &Path,
    path: &Path,
    body: &[u8],
    write: impl FnOnce(&mut std::fs::File, &[u8]) -> std::io::Result<()>,
) -> std::io::Result<()> {
    let pid = std::process::id();
    for _ in 0..60 {
        let n = TMP_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let tmp = dir.join(format!(".round.json.tmp.{pid}.{n}"));
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)
        {
            Ok(mut f) => {
                let done = write(&mut f, body)
                    .and_then(|()| f.sync_all())
                    .and_then(|()| {
                        drop(f);
                        std::fs::rename(&tmp, path)
                    });
                if done.is_ok() {
                    sync_dir(dir);
                } else {
                    drop(std::fs::remove_file(&tmp));
                }
                return done;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::new(
        std::io::ErrorKind::AlreadyExists,
        "could not allocate temporary file for round.json",
    ))
}

/// Writes the round record into `dir` atomically.
///
/// # Errors
/// When it cannot be encoded or written.
pub fn file_record(dir: &Path, record: &RoundRecord) -> std::io::Result<()> {
    let version = if record.incomplete {
        INCOMPLETE_VERSION
    } else {
        ROUND_VERSION
    };
    let record = RoundRecord {
        version,
        ..record.clone()
    };
    let text = serde_json::to_string_pretty(&record).map_err(std::io::Error::other)?;
    let body = format!("{text}\n");
    atomic_write(dir, &record_path(dir), body.as_bytes())
}

/// A record of this format.
#[must_use]
pub fn record(
    repo: &str,
    branch: &str,
    head: &str,
    round: u32,
    ledger: Vec<LedgerRow>,
) -> RoundRecord {
    RoundRecord {
        version: ROUND_VERSION,
        repo: repo.to_owned(),
        branch: branch.to_owned(),
        head: head.to_owned(),
        round,
        finished_at_ms: now_ms(),
        started_at_ms: 0,
        ledger,
        restart: false,
        scope: String::new(),
        incomplete: false,
        from: String::new(),
        carry_from: String::new(),
        read: None,
        lens_reads: None,
        covered: None,
        owed: false,
        not_carried: None,
    }
}

/// The digest of `value` as JSON.
pub(crate) fn hash(value: &impl Serialize) -> String {
    use sha2::Digest as _;
    let text = serde_json::to_string(value).unwrap_or_default();
    let bytes = sha2::Sha256::digest(text.as_bytes());
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod off_history_tests;

#[cfg(test)]
mod tests {
    use super::{ROUND_VERSION, RoundRecord, file_record, periodic_rescan, read_record, record};

    /// The version `dir`'s record was written at, and whether a binary that reads only the finished
    /// format — 0.67.0's `read_record` — would take it as a round.
    fn as_written(dir: &std::path::Path) -> (u64, bool) {
        let text = std::fs::read_to_string(super::record_path(dir)).unwrap();
        let raw: serde_json::Value = serde_json::from_str(&text).unwrap();
        let old = serde_json::from_str::<RoundRecord>(&text)
            .ok()
            .filter(|r| r.version == ROUND_VERSION);
        (raw["version"].as_u64().unwrap(), old.is_some())
    }

    /// A finished round's link is written at the format every binary reads; an incomplete one's at
    /// the next, which a binary knowing only the first skips; this binary reads both.
    #[test]
    fn an_incomplete_link_is_a_format_older_binaries_skip_and_this_one_reads() {
        let (done, cut) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let finished = record("/r", "b", "h", 1, Vec::new());
        file_record(done.path(), &finished).unwrap();
        let incomplete = RoundRecord {
            incomplete: true,
            ..finished
        };
        file_record(cut.path(), &incomplete).unwrap();
        assert_eq!(as_written(done.path()), (1, true));
        assert_eq!(as_written(cut.path()), (2, false));
        assert!(read_record(done.path()).is_some_and(|r| !r.incomplete));
        assert!(read_record(cut.path()).is_some_and(|r| r.incomplete));
    }

    #[test]
    fn every_nth_round_rescans_and_zero_never_does() {
        assert!(!periodic_rescan(2, 3));
        assert!(periodic_rescan(3, 3));
        assert!(periodic_rescan(6, 3));
        assert!(periodic_rescan(2, 1));
        assert!(!periodic_rescan(3, 0));
    }

    #[test]
    fn file_record_writes_atomically_and_cleans_up_temp_files() {
        let dir = tempfile::tempdir().unwrap();
        let first = record("/r", "b", "h1", 1, Vec::new());
        file_record(dir.path(), &first).unwrap();
        let second = record("/r", "b", "h2", 2, Vec::new());
        file_record(dir.path(), &second).unwrap();
        assert_eq!(read_record(dir.path()).unwrap().head, "h2");
        let entries: Vec<String> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            entries,
            ["round.json"],
            "no leftover tmp files: {entries:?}"
        );
        // On failure (round.json is a directory), the temp file is also cleaned up.
        let blocked = tempfile::tempdir().unwrap();
        std::fs::create_dir(super::record_path(blocked.path())).unwrap();
        assert!(file_record(blocked.path(), &first).is_err());
        let entries: Vec<String> = std::fs::read_dir(blocked.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            entries,
            ["round.json"],
            "tmp file cleaned on error: {entries:?}"
        );
    }

    #[test]
    fn interrupted_write_leaves_previous_round_json_intact_and_locatable() {
        use std::io::Write;
        let repo = tempfile::tempdir().unwrap();
        let runs = tempfile::tempdir().unwrap();
        let git = |args: &[&str]| {
            let out = std::process::Command::new("git")
                .arg("-C")
                .arg(repo.path())
                .args(args)
                .env("GIT_AUTHOR_NAME", "t")
                .env("GIT_AUTHOR_EMAIL", "t@example.com")
                .env("GIT_COMMITTER_NAME", "t")
                .env("GIT_COMMITTER_EMAIL", "t@example.com")
                .output()
                .unwrap();
            assert!(out.status.success(), "git {args:?}");
            String::from_utf8(out.stdout).unwrap().trim().to_owned()
        };
        git(&["init", "-q", "-b", "main"]);
        std::fs::write(repo.path().join("a.rs"), "1\n").unwrap();
        git(&["add", "."]);
        git(&["commit", "-qm", "init"]);
        let head = git(&["rev-parse", "HEAD"]);
        let common = crate::git::common_dir(repo.path()).unwrap();
        let r1 = runs.path().join("r1");
        std::fs::create_dir(&r1).unwrap();
        let valid = record(&common, "main", &head, 1, Vec::new());
        file_record(&r1, &valid).unwrap();

        // Simulate a write that writes truncated JSON and fails before rename.
        let err = super::atomic_write_with(
            &r1,
            &super::record_path(&r1),
            b"{\"version\":1",
            |f, bytes| {
                f.write_all(bytes)?;
                Err(std::io::Error::new(
                    std::io::ErrorKind::Interrupted,
                    "simulated crash mid-write",
                ))
            },
        )
        .unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::Interrupted);

        // No temporary file was left behind and the previous valid record is still located.
        let entries: Vec<String> = std::fs::read_dir(&r1)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(entries, ["round.json"], "tmp file cleaned up: {entries:?}");

        // Even if a hard kill left a stray torn tmp file beside round.json, locate still reads
        // the intact previous round.json cleanly.
        std::fs::write(r1.join(".round.json.tmp.99999.0"), "{\"version\":1").unwrap();
        let located = super::locate(
            runs.path(),
            repo.path(),
            (&common, Some("main"), ""),
            false,
            None,
        )
        .expect("previous valid round.json must remain locatable");
        assert_eq!(located.record.head, head);
        assert_eq!(located.record.round, 1);
    }

    #[test]
    fn locate_refuses_restart_records_and_never_anchors_a_fresh_delta_on_one() {
        let repo = tempfile::tempdir().unwrap();
        let runs = tempfile::tempdir().unwrap();
        let git = |args: &[&str]| {
            let out = std::process::Command::new("git")
                .arg("-C")
                .arg(repo.path())
                .args(args)
                .env("GIT_AUTHOR_NAME", "t")
                .env("GIT_AUTHOR_EMAIL", "t@example.com")
                .env("GIT_COMMITTER_NAME", "t")
                .env("GIT_COMMITTER_EMAIL", "t@example.com")
                .output()
                .unwrap();
            assert!(out.status.success(), "git {args:?}");
            String::from_utf8(out.stdout).unwrap().trim().to_owned()
        };
        git(&["init", "-q", "-b", "main"]);
        std::fs::write(repo.path().join("a.rs"), "1\n").unwrap();
        git(&["add", "."]);
        git(&["commit", "-qm", "init"]);
        let head = git(&["rev-parse", "HEAD"]);
        let common = crate::git::common_dir(repo.path()).unwrap();
        let r1 = runs.path().join("r1");
        std::fs::create_dir(&r1).unwrap();
        let mut rec = record(&common, "main", &head, 1, Vec::new());
        rec.restart = true;
        file_record(&r1, &rec).unwrap();
        assert_eq!(
            super::locate(
                runs.path(),
                repo.path(),
                (&common, Some("main"), ""),
                false,
                None
            ),
            Err(super::Unchained::Restarted)
        );
        assert_eq!(
            super::locate(
                runs.path(),
                repo.path(),
                (&common, Some("main"), ""),
                true,
                Some(&head)
            ),
            Err(super::Unchained::Fresh),
            "a fresh delta must not anchor on a restart: true record"
        );
    }
}
