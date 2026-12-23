//! What an unchained run names without judging, and what it keeps of it for an INCOMPLETE link
//! (realm @nick/craft, nodes #982, #1059).

use std::path::Path;

use super::unjudged;
use crate::chain::{self, Key, Unchained};
use crate::ledger::LedgerRow;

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

/// A round off a rewritten branch's history is named, its rows kept by nothing; the same round on
/// the history, set aside by `fresh`, is named with its rows.
#[test]
fn a_round_off_the_history_is_named_and_none_of_its_rows_kept() {
    let repo = tempfile::tempdir().unwrap();
    git(repo.path(), &["init", "-q", "-b", "main"]);
    std::fs::write(repo.path().join("a.rs"), "1\n").unwrap();
    git(repo.path(), &["add", "."]);
    git(repo.path(), &["commit", "-qm", "init"]);
    let head = git(repo.path(), &["rev-parse", "HEAD"]);
    let common = crate::git::common_dir(repo.path()).unwrap();
    let runs = tempfile::tempdir().unwrap();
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
    chain::file_record(&r1, &chain::record(&common, "main", &head, 1, vec![open])).unwrap();
    let key = Key {
        repo: &common,
        branch: "main",
        scope: "",
    };
    let (named, rows) = unjudged(runs.path(), repo.path(), key, Unchained::Fresh);
    assert_eq!((named.map(|n| n.open), rows.len()), (Some(1), 1));
    std::fs::write(repo.path().join("a.rs"), "2\n").unwrap();
    git(repo.path(), &["commit", "--amend", "-qam", "rewritten"]);
    let (named, rows) = unjudged(runs.path(), repo.path(), key, Unchained::OffHistory);
    let named = named.unwrap();
    assert_eq!(
        (named.round, named.head.as_str(), named.open),
        (1, head.as_str(), 1)
    );
    assert_eq!(named.severe[0].title, "open-high");
    assert!(rows.is_empty(), "named only, never carried: {rows:?}");
    let (named, rows) = unjudged(runs.path(), repo.path(), key, Unchained::Fresh);
    assert_eq!(named.map(|n| n.head), Some(head), "fresh names it too");
    assert!(rows.is_empty(), "named only, never carried: {rows:?}");
    for why in [
        Unchained::NoBranch,
        Unchained::NoPriorRound,
        Unchained::Nested,
    ] {
        let (named, rows) = unjudged(runs.path(), repo.path(), key, why);
        assert!(named.is_none() && rows.is_empty(), "{why:?}");
    }
}

/// Past a restart marker, `fresh` or not, the names it kept, with no rows; nothing past one that
/// kept none.
#[test]
fn a_restart_marker_names_what_it_kept_with_no_rows() {
    let repo = tempfile::tempdir().unwrap();
    git(repo.path(), &["init", "-q", "-b", "main"]);
    git(
        repo.path(),
        &["commit", "-q", "--allow-empty", "-m", "init"],
    );
    let head = git(repo.path(), &["rev-parse", "HEAD"]);
    let common = crate::git::common_dir(repo.path()).unwrap();
    let kept = crate::rereview::NotCarried {
        round: 4,
        open: 2,
        ..crate::rereview::NotCarried::default()
    };
    let key = Key {
        repo: &common,
        branch: "main",
        scope: "",
    };
    for not_carried in [Some(kept), None] {
        let runs = tempfile::tempdir().unwrap();
        let marker = chain::RoundRecord {
            restart: true,
            not_carried: not_carried.clone(),
            ..chain::record(&common, "main", &head, 1, Vec::new())
        };
        let dir = runs.path().join("marker");
        std::fs::create_dir(&dir).unwrap();
        chain::file_record(&dir, &marker).unwrap();
        for why in [Unchained::Restarted, Unchained::Fresh] {
            let (named, rows) = unjudged(runs.path(), repo.path(), key, why);
            assert_eq!((named, rows), (not_carried.clone(), Vec::new()), "{why:?}");
        }
    }
}
