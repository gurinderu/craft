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
/// the history, set aside by `fresh`, is named with its rows; no other reason names any.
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
    let (named, _) = unjudged(runs.path(), repo.path(), key, Unchained::OffHistory);
    assert!(named.is_none(), "a round on the history is not off it");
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
        Unchained::Restarted,
        Unchained::Nested,
    ] {
        let (named, rows) = unjudged(runs.path(), repo.path(), key, why);
        assert!(named.is_none() && rows.is_empty(), "{why:?}");
    }
}
