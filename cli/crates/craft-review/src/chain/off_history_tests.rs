//! Which round a run names when no round of its branch is on `HEAD`'s history, and when it says
//! so (realm @nick/craft, node #1059).

use std::path::Path;

use super::{Key, RoundRecord, Unchained, file_record, locate, newest_off_history, record};

fn git(dir: &Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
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

/// A repository on `main` with one commit; its shared git directory and that commit.
fn repo() -> (tempfile::TempDir, String, String) {
    let repo = tempfile::tempdir().unwrap();
    git(repo.path(), &["init", "-q", "-b", "main"]);
    std::fs::write(repo.path().join("a.rs"), "1\n").unwrap();
    git(repo.path(), &["add", "."]);
    git(repo.path(), &["commit", "-qm", "init"]);
    let head = git(repo.path(), &["rev-parse", "HEAD"]);
    let common = crate::git::common_dir(repo.path()).unwrap();
    (repo, common, head)
}

/// Rewrites `HEAD` so the commit it named leaves its history; the new head.
fn rewrite(repo: &Path, text: &str) -> String {
    std::fs::write(repo.join("a.rs"), text).unwrap();
    git(repo, &["commit", "--amend", "-qam", text]);
    git(repo, &["rev-parse", "HEAD"])
}

/// Files `rec` in `<runs>/<name>`.
fn file(runs: &Path, name: &str, rec: &RoundRecord) {
    let dir = runs.join(name);
    std::fs::create_dir(&dir).unwrap();
    file_record(&dir, rec).unwrap();
}

fn round(common: &str, branch: &str, head: &str, n: u32, at: u64) -> RoundRecord {
    RoundRecord {
        started_at_ms: at,
        ..record(common, branch, head, n, Vec::new())
    }
}

fn located(runs: &Path, repo: &Path, common: &str) -> Result<u32, Unchained> {
    locate(runs, repo, (common, Some("main"), ""), false, None).map(|p| p.record.round)
}

#[test]
fn a_branch_whose_only_rounds_are_off_its_history_says_so_and_names_the_newest_past_restarts() {
    let (repo, common, old) = repo();
    let runs = tempfile::tempdir().unwrap();
    file(runs.path(), "r1", &round(&common, "main", &old, 1, 10));
    let older = rewrite(repo.path(), "2\n");
    file(runs.path(), "r2", &round(&common, "main", &older, 2, 20));
    let marker = RoundRecord {
        restart: true,
        ..round(&common, "main", &older, 3, 30)
    };
    file(runs.path(), "marker", &marker);
    // Another branch's and another scope's rounds, newer still, belong to other chains.
    file(
        runs.path(),
        "other",
        &round(&common, "topic", &older, 7, 40),
    );
    let scoped = RoundRecord {
        scope: "src".into(),
        ..round(&common, "main", &older, 8, 50)
    };
    file(runs.path(), "scoped", &scoped);
    rewrite(repo.path(), "3\n");
    assert_eq!(
        located(runs.path(), repo.path(), &common),
        Err(Unchained::OffHistory)
    );
    let key = Key {
        repo: &common,
        branch: "main",
        scope: "",
    };
    let named = newest_off_history(runs.path(), repo.path(), key).unwrap();
    assert_eq!((named.record.round, named.record.head), (2, older));
    assert_eq!(named.dir, runs.path().join("r2"));
}

#[test]
fn a_round_on_the_history_is_still_built_on_past_a_newer_one_off_it() {
    let (repo, common, old) = repo();
    let runs = tempfile::tempdir().unwrap();
    git(
        repo.path(),
        &["commit", "-q", "--allow-empty", "-m", "next"],
    );
    let gone = git(repo.path(), &["rev-parse", "HEAD"]);
    file(runs.path(), "r1", &round(&common, "main", &old, 1, 10));
    file(runs.path(), "r2", &round(&common, "main", &gone, 2, 20));
    git(repo.path(), &["reset", "-q", "--hard", &old]);
    assert_eq!(located(runs.path(), repo.path(), &common), Ok(1));
    // The newest round off the history is the one named, however new a round on it is.
    file(runs.path(), "r3", &round(&common, "main", &old, 3, 30));
    let key = Key {
        repo: &common,
        branch: "main",
        scope: "",
    };
    let off = newest_off_history(runs.path(), repo.path(), key).unwrap();
    assert_eq!((off.record.round, off.record.head), (2, gone));
}

/// A restart marker on the history gives way to a round off it only when that one was filed after
/// the marker's run started, whenever its own run did; a round that reviewed does not give way.
#[test]
fn a_restart_marker_gives_way_only_to_a_round_off_the_history_its_run_could_not_see() {
    let (repo, common, old) = repo();
    let new = rewrite(repo.path(), "2\n");
    let found = |restart: bool, (started, filed): (u64, u64)| {
        let runs = tempfile::tempdir().unwrap();
        let on = RoundRecord {
            restart,
            ..round(&common, "main", &new, 1, 20)
        };
        file(runs.path(), "on", &on);
        let off = RoundRecord {
            finished_at_ms: filed,
            ..round(&common, "main", &old, 2, started)
        };
        file(runs.path(), "off", &off);
        located(runs.path(), repo.path(), &common)
    };
    assert_eq!(found(true, (10, 19)), Err(Unchained::Restarted));
    assert_eq!(found(true, (10, 20)), Err(Unchained::Restarted));
    assert_eq!(found(true, (10, 21)), Err(Unchained::OffHistory));
    assert_eq!(found(true, (21, 22)), Err(Unchained::OffHistory));
    assert_eq!(found(false, (21, 22)), Ok(1));
}

/// A round off the history filed since the marker's run started is the one named, though another
/// off it started later and was filed before.
#[test]
fn a_round_the_marker_saw_does_not_hide_one_it_could_not() {
    let (repo, common, old) = repo();
    let new = rewrite(repo.path(), "2\n");
    let runs = tempfile::tempdir().unwrap();
    for (n, started, filed) in [(2, 10, 21), (3, 15, 19)] {
        let off = RoundRecord {
            finished_at_ms: filed,
            ..round(&common, "main", &old, n, started)
        };
        file(runs.path(), &format!("r{n}"), &off);
    }
    let marker = RoundRecord {
        restart: true,
        ..round(&common, "main", &new, 1, 20)
    };
    file(runs.path(), "marker", &marker);
    let key = Key {
        repo: &common,
        branch: "main",
        scope: "",
    };
    let off = || match super::last(runs.path(), repo.path(), key) {
        Some(super::Last::Off { rounds, marker }) => {
            let rounds: Vec<u32> = rounds.iter().map(|r| r.record.round).collect();
            (rounds, marker.map(|m| m.dir))
        }
        _ => panic!("the round it names is off the history"),
    };
    assert_eq!(off(), (vec![2], Some(runs.path().join("marker"))));
    // Every round filed since comes, the later started first.
    let late = RoundRecord {
        finished_at_ms: 22,
        ..round(&common, "main", &old, 4, 12)
    };
    file(runs.path(), "r4", &late);
    assert_eq!(off().0, [4, 2]);
    // With no marker on the history, none comes with the newest round off it.
    std::fs::remove_dir_all(runs.path().join("marker")).unwrap();
    assert_eq!(off(), (vec![3], None));
}

#[test]
fn with_no_round_off_the_history_but_restart_markers_there_is_no_prior_round() {
    let (repo, common, old) = repo();
    let runs = tempfile::tempdir().unwrap();
    assert_eq!(
        located(runs.path(), repo.path(), &common),
        Err(Unchained::NoPriorRound)
    );
    let marker = RoundRecord {
        restart: true,
        ..round(&common, "main", &old, 1, 10)
    };
    file(runs.path(), "marker", &marker);
    file(runs.path(), "other", &round(&common, "topic", &old, 1, 10));
    rewrite(repo.path(), "2\n");
    assert_eq!(
        located(runs.path(), repo.path(), &common),
        Err(Unchained::NoPriorRound)
    );
    let key = Key {
        repo: &common,
        branch: "main",
        scope: "",
    };
    assert!(newest_off_history(runs.path(), repo.path(), key).is_none());
}

#[test]
fn the_off_history_reason_names_the_rewrite_and_the_unjudged_findings() {
    let why = Unchained::OffHistory.reason();
    for part in [
        "this branch has an earlier round whose head is not on HEAD's history",
        "a rebase, a force-push, a reused branch name, or a HEAD checked out behind it",
        "and none on it to build on",
        "any open findings of that round were not judged here",
    ] {
        assert!(why.contains(part), "{why}");
    }
    assert!(!why.contains("newest"), "one filed late is not: {why}");
}

/// A link written before the summary was kept reads as one that keeps none; one keeping it
/// writes it beside the fields a binary that knows none of it reads, and reads it back.
#[test]
fn a_link_reads_with_and_without_the_kept_summary() {
    let old = serde_json::json!({
        "version": 2, "repo": "/r", "branch": "b", "head": "h", "round": 1,
        "finishedAtMs": 1, "ledger": [], "incomplete": true
    });
    let read: RoundRecord = serde_json::from_value(old).unwrap();
    assert!(read.not_carried.is_none());
    let named = crate::rereview::NotCarried {
        run: "/runs/r1".into(),
        round: 1,
        head: "abc".into(),
        open: 2,
        severe: Vec::new(),
        earlier: None,
    };
    let dir = tempfile::tempdir().unwrap();
    let rec = RoundRecord {
        incomplete: true,
        not_carried: Some(named.clone()),
        ..record("/r", "b", "h", 2, Vec::new())
    };
    file_record(dir.path(), &rec).unwrap();
    let text = std::fs::read_to_string(super::record_path(dir.path())).unwrap();
    let raw: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(raw["notCarried"]["open"], serde_json::json!(2), "{raw}");
    assert_eq!(
        super::read_record(dir.path()).unwrap().not_carried,
        Some(named)
    );
    assert!(raw["notCarried"].get("earlier").is_none(), "{raw}");
    let plain = record("/r", "b", "h", 2, Vec::new());
    let raw = serde_json::to_value(&plain).unwrap();
    assert!(raw.get("notCarried").is_none(), "{raw}");
}

/// A summary written before it kept an earlier round reads as one that keeps none; one keeping
/// it reads it back, down the chain (realm @nick/craft, node #1059).
#[test]
fn a_kept_summary_reads_with_and_without_an_earlier_round() {
    let old =
        serde_json::json!({"run": "/runs/r2", "round": 1, "head": "h2", "open": 1, "severe": []});
    let read: crate::rereview::NotCarried = serde_json::from_value(old).unwrap();
    assert!(read.earlier.is_none());
    let chained = crate::rereview::NotCarried {
        earlier: Some(Box::new(crate::rereview::NotCarried {
            head: "h1".into(),
            open: 3,
            ..read.clone()
        })),
        ..read
    };
    let raw = serde_json::to_value(&chained).unwrap();
    assert_eq!(raw["earlier"]["head"], serde_json::json!("h1"), "{raw}");
    let back: crate::rereview::NotCarried = serde_json::from_value(raw).unwrap();
    assert_eq!(back, chained);
}
