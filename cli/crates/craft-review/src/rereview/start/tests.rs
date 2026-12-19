use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

use super::{quiet_deferrals, take_ledger};
use crate::ledger::{Deferral, LedgerRow};
use crate::rereview::{Chain, Fate};

/// Runs git in `dir`, author and committer dated `date`, its stdout trimmed.
fn git(dir: &Path, date: &str, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.com")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.com")
        .env("GIT_AUTHOR_DATE", date)
        .env("GIT_COMMITTER_DATE", date)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}");
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

/// A trunk of two commits, `src/lib.rs` written on 2026-05-01 and `src/other.rs` changed on
/// 2026-05-05, and `HEAD` on its second; the first commit's id is returned.
fn repo() -> (tempfile::TempDir, String) {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let first = "2026-05-01T12:00:00+0000";
    git(d, first, &["init", "-q", "-b", "main"]);
    std::fs::create_dir_all(d.join("src")).unwrap();
    std::fs::write(d.join("src/lib.rs"), "1\n").unwrap();
    std::fs::write(d.join("src/other.rs"), "1\n").unwrap();
    git(d, first, &["add", "."]);
    git(d, first, &["commit", "-qm", "one"]);
    let one = git(d, first, &["rev-parse", "HEAD"]);
    let later = "2026-05-05T12:00:00+0000";
    std::fs::write(d.join("src/other.rs"), "2\n").unwrap();
    git(d, later, &["commit", "-qam", "two"]);
    git(
        d,
        later,
        &["update-ref", "refs/remotes/origin/main", "HEAD"],
    );
    (t, one)
}

fn deferred(file: &str, severity: &str, disposition: &str, d: Option<Deferral>) -> LedgerRow {
    LedgerRow {
        file: file.into(),
        line: 1,
        severity: severity.into(),
        tier: "confirmed".into(),
        disposition: disposition.into(),
        title: "t".into(),
        deferral: d,
        ..LedgerRow::default()
    }
}

fn question(commit: &str, when: &str) -> Deferral {
    Deferral {
        id: "question-abcdef0123".into(),
        commit: commit.into(),
        when: when.into(),
        ..Deferral::default()
    }
}

#[test]
fn a_deferral_is_quiet_by_the_memorys_anchor_and_never_on_a_high_or_another_disposition() {
    let (t, one) = repo();
    let ledger = [
        // By its date: src/lib.rs unchanged since the trunk's last commit before 2026-05-03.
        deferred(
            "src/lib.rs",
            "Medium",
            "deferred",
            Some(question("", "2026-05-03")),
        ),
        // By its date: src/other.rs changed after it.
        deferred(
            "src/other.rs",
            "Medium",
            "deferred",
            Some(question("", "2026-05-03")),
        ),
        deferred("src/lib.rs", "Low", "deferred", Some(question(&one, ""))),
        deferred("src/other.rs", "Low", "deferred", Some(question(&one, ""))),
        deferred(
            "src/lib.rs",
            "High",
            "deferred",
            Some(question("", "2026-05-03")),
        ),
        deferred(
            "src/lib.rs",
            "critical",
            "deferred",
            Some(question(&one, "")),
        ),
        deferred("src/lib.rs", "Medium", "open", Some(question(&one, ""))),
        deferred("src/lib.rs", "Medium", "deferred", None),
        deferred("src/lib.rs", "Medium", "deferred", Some(question("", ""))),
        // No file: the whole tree, which changed since the first commit.
        deferred("", "Medium", "deferred", Some(question(&one, ""))),
        deferred("", "Medium", "deferred", Some(question("", "2026-05-07"))),
    ];
    assert_eq!(
        quiet_deferrals(t.path(), &ledger),
        BTreeSet::from([0, 2, 10])
    );
}

#[test]
fn a_deferred_row_is_carried_as_deferred_by_its_place_among_the_quiet() {
    let rows = vec![
        deferred("a", "Medium", "closed", None),
        deferred("a", "Medium", "deferred", Some(question("c", ""))),
        deferred("a", "Medium", "deferred", Some(question("c", ""))),
    ];
    let mut c = Chain::default();
    take_ledger(&mut c, rows, &BTreeSet::from([2]));
    let fates: Vec<Fate> = c.priors.iter().map(|p| p.fate).collect();
    assert_eq!(fates, [Fate::Pending, Fate::Deferred]);
    assert_eq!(c.tombstones.len(), 1);
}

#[test]
fn since_for_a_finished_prior_never_skips_commits_when_asked_from_is_ahead_or_diverged() {
    let (t, one) = repo();
    let d = t.path();
    let two = git(d, "2026-05-05T12:00:00+0000", &["rev-parse", "HEAD"]);
    // Linear history: one -> two -> three. Finished prior has head=one, asked_from=two (ahead!).
    std::fs::write(d.join("src/lib.rs"), "3\n").unwrap();
    git(d, "2026-05-06T12:00:00+0000", &["commit", "-qam", "three"]);
    let finished_at_one = crate::chain::record("/r", "main", &one, 1, Vec::new());
    let start = super::join::since(d, &finished_at_one, Some(&two)).unwrap();
    assert_eq!(
        start, one,
        "asked_from ahead of finished prior head must not skip record.head..asked_from"
    );
    // Diverged history: branch off `one`, commit `side`, merge `side` into `main`.
    git(
        d,
        "2026-05-06T12:00:00+0000",
        &["checkout", "-qb", "side", &one],
    );
    std::fs::write(d.join("src/side.rs"), "s\n").unwrap();
    git(d, "2026-05-06T12:00:00+0000", &["add", "."]);
    git(d, "2026-05-06T12:00:00+0000", &["commit", "-qm", "side"]);
    let side = git(d, "2026-05-06T12:00:00+0000", &["rev-parse", "HEAD"]);
    git(d, "2026-05-06T12:00:00+0000", &["checkout", "-q", "main"]);
    git(
        d,
        "2026-05-07T12:00:00+0000",
        &["merge", "-q", "--no-ff", "-m", "merge side", &side],
    );
    let finished_at_side = crate::chain::record("/r", "main", &side, 2, Vec::new());
    let start = super::join::since(d, &finished_at_side, Some(&two)).unwrap();
    assert_eq!(
        start, one,
        "diverged finished prior head and asked_from must meet at their merge-base"
    );
}

#[test]
fn covered_base_invalidates_covered_priors_across_incomplete_rounds_including_carry_from_to_since()
{
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let ts = "2026-05-01T12:00:00+0000";
    git(d, ts, &["init", "-q", "-b", "main"]);
    std::fs::create_dir_all(d.join("src")).unwrap();
    std::fs::write(d.join("src/lib.rs"), "1\n").unwrap();
    std::fs::write(d.join("src/keep.rs"), "1\n").unwrap();
    std::fs::write(d.join("src/other.rs"), "1\n").unwrap();
    git(d, ts, &["add", "."]);
    git(d, ts, &["commit", "-qm", "c1"]);
    let c1 = git(d, ts, &["rev-parse", "HEAD"]);

    // Change src/lib.rs in c1..c2 (carry_from..since).
    std::fs::write(d.join("src/lib.rs"), "2\n").unwrap();
    git(d, ts, &["commit", "-qam", "c2"]);
    let c2 = git(d, ts, &["rev-parse", "HEAD"]);

    // Change only src/other.rs in c2..c3; src/lib.rs and src/keep.rs untouched in c2..c3.
    std::fs::write(d.join("src/other.rs"), "2\n").unwrap();
    git(d, ts, &["commit", "-qam", "c3"]);
    let c3 = git(d, ts, &["rev-parse", "HEAD"]);

    let covered_row = |file: &str| LedgerRow {
        file: file.into(),
        line: 1,
        severity: "Medium".into(),
        tier: "confirmed".into(),
        disposition: "covered".into(),
        title: format!("rule hit in {file}"),
        covered_by: "rule-0000000001".into(),
        rule_basis: "basis-hash".into(),
        ..LedgerRow::default()
    };

    // Case 1: incomplete prior with BOTH since (from=c2) and carry_from (c1) non-empty.
    // src/lib.rs changed in carry_from..since (c1..c2) -> must be invalidated (Fate::Pending).
    // src/keep.rs was untouched since c1 -> stays Fate::Covered.
    let mut rec = crate::chain::record(
        "/r",
        "main",
        &c3,
        2,
        vec![covered_row("src/lib.rs"), covered_row("src/keep.rs")],
    );
    rec.incomplete = true;
    rec.from = c2;
    rec.carry_from = c1.clone();
    let prior = crate::chain::Prior {
        dir: d.join("r2"),
        record: rec,
        joined: false,
        asked_from: None,
    };
    let mut chain = Chain::default();
    super::join::join(d, &mut chain, prior, 0);
    assert_eq!(
        chain.priors.iter().map(|p| p.fate).collect::<Vec<_>>(),
        [Fate::Pending, Fate::Covered],
        "covered_base must use merge_base(since, carry_from) so c1..c2 invalidates src/lib.rs"
    );

    // Case 2: incomplete rescan prior with empty from ("") and carry_from = c1.
    let mut rec_rescan = crate::chain::record(
        "/r",
        "main",
        &c3,
        2,
        vec![covered_row("src/lib.rs"), covered_row("src/keep.rs")],
    );
    rec_rescan.incomplete = true;
    rec_rescan.from = String::new();
    rec_rescan.carry_from = c1;
    let prior_rescan = crate::chain::Prior {
        dir: d.join("r2b"),
        record: rec_rescan,
        joined: false,
        asked_from: None,
    };
    let mut chain_rescan = Chain::default();
    super::join::join(d, &mut chain_rescan, prior_rescan, 0);
    assert_eq!(
        chain_rescan
            .priors
            .iter()
            .map(|p| p.fate)
            .collect::<Vec<_>>(),
        [Fate::Pending, Fate::Covered],
        "covered_base must use carry_from when since is empty on an incomplete rescan"
    );
}
