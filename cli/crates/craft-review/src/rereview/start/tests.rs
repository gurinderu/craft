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

fn covered_and_dismissed_rows() -> Vec<LedgerRow> {
    vec![
        LedgerRow {
            file: "src/lib.rs".into(),
            line: 1,
            severity: "Medium".into(),
            tier: "confirmed".into(),
            disposition: "covered".into(),
            title: "rule hit".into(),
            covered_by: "rule-0000000001".into(),
            rule_basis: "basis-hash".into(),
            ..LedgerRow::default()
        },
        LedgerRow {
            file: "src/lib.rs".into(),
            line: 1,
            severity: "High".into(),
            tier: "confirmed".into(),
            disposition: "rejected".into(),
            title: "author rejected".into(),
            ..LedgerRow::default()
        },
        LedgerRow {
            file: "src/lib.rs".into(),
            line: 1,
            severity: "Medium".into(),
            tier: "confirmed".into(),
            disposition: "justified".into(),
            title: "author justified".into(),
            ..LedgerRow::default()
        },
    ]
}

#[test]
fn lost_carry_from_fails_closed_for_covered_and_dismissed_priors() {
    let (t, c1) = repo();
    let d = t.path();
    let ts = "2026-05-06T12:00:00+0000";
    let head = git(d, ts, &["rev-parse", "HEAD"]);

    // Create an orphan commit that is NOT an ancestor of `main` (simulates a history rewrite).
    git(d, ts, &["checkout", "--orphan", "rewritten"]);
    std::fs::write(d.join("src/orphan.rs"), "o\n").unwrap();
    git(d, ts, &["add", "."]);
    git(d, ts, &["commit", "-qm", "orphan"]);
    let lost = git(d, ts, &["rev-parse", "HEAD"]);
    git(d, ts, &["checkout", "-q", "main"]);

    // Case 1: incomplete rescan whose `carry_from` is no longer an ancestor.
    let mut rec = crate::chain::record("/r", "main", &head, 2, covered_and_dismissed_rows());
    rec.incomplete = true;
    rec.from = String::new();
    rec.carry_from = lost.clone();
    let mut chain = Chain::default();
    super::join::join(
        d,
        &mut chain,
        crate::chain::Prior {
            dir: d.join("r2"),
            record: rec,
            joined: false,
            asked_from: None,
        },
        0,
    );
    let prior = chain.prior.as_ref().unwrap();
    assert_eq!(prior.carry_from, crate::rereview::CarryFrom::Uncheckable);
    assert_eq!(prior.carry_from(), None);
    assert_eq!(
        chain.priors.iter().map(|p| p.fate).collect::<Vec<_>>(),
        [Fate::Pending, Fate::Pending, Fate::Pending],
        "lost carry_from must fail closed for covered, rejected, and justified priors"
    );
    let ctx = crate::prompts::PromptContext::fixture(d.to_str().unwrap(), &c1);
    let profiles = crate::profile::Profile::all().unwrap();
    let tasks = crate::rereview::tasks(&ctx, &chain, &profiles).unwrap();
    assert!(
        tasks
            .iter()
            .all(|t| matches!(t.kind, crate::state::TaskKind::Adjudicate { .. })),
        "lost carry_from must adjudicate rather than emit carry-checks against record.head: {tasks:?}"
    );

    // Case 2: incomplete delta whose `from` (the implicit carry base) is no longer an ancestor.
    let mut rec_from = crate::chain::record("/r", "main", &head, 2, covered_and_dismissed_rows());
    rec_from.incomplete = true;
    rec_from.from = lost;
    rec_from.carry_from = String::new();
    let mut chain_from = Chain::default();
    super::join::join(
        d,
        &mut chain_from,
        crate::chain::Prior {
            dir: d.join("r2b"),
            record: rec_from,
            joined: false,
            asked_from: None,
        },
        0,
    );
    assert_eq!(
        chain_from.prior.as_ref().unwrap().carry_from,
        crate::rereview::CarryFrom::Uncheckable
    );
    assert_eq!(
        chain_from.priors.iter().map(|p| p.fate).collect::<Vec<_>>(),
        [Fate::Pending, Fate::Pending, Fate::Pending],
        "lost incomplete `from` must also fail closed for dismissed and covered priors"
    );
}

#[test]
fn lost_carry_from_with_valid_since_and_empty_incomplete_rescan_fail_closed() {
    let (t, _c1) = repo();
    let d = t.path();
    let ts = "2026-05-06T12:00:00+0000";
    let head = git(d, ts, &["rev-parse", "HEAD"]);
    git(d, ts, &["checkout", "--orphan", "rewritten"]);
    std::fs::write(d.join("src/orphan.rs"), "o\n").unwrap();
    git(d, ts, &["add", "."]);
    git(d, ts, &["commit", "-qm", "orphan"]);
    let lost = git(d, ts, &["rev-parse", "HEAD"]);
    git(d, ts, &["checkout", "-q", "main"]);

    // Case 1: valid ancestor `from = head` (non-empty `since`, `src/lib.rs` unchanged in `since..HEAD`)
    // paired with lost `carry_from` — pins `covered_base` returning "" instead of falling back to `since`.
    let mut rec_since = crate::chain::record("/r", "main", &head, 2, covered_and_dismissed_rows());
    rec_since.incomplete = true;
    rec_since.from = head.clone();
    rec_since.carry_from = lost;
    let mut chain_since = Chain::default();
    super::join::join(
        d,
        &mut chain_since,
        crate::chain::Prior {
            dir: d.join("r2c"),
            record: rec_since,
            joined: false,
            asked_from: None,
        },
        0,
    );
    let prior_since = chain_since.prior.as_ref().unwrap();
    assert_eq!(prior_since.since, head);
    assert_eq!(
        prior_since.carry_from,
        crate::rereview::CarryFrom::Uncheckable
    );
    assert_eq!(
        chain_since
            .priors
            .iter()
            .map(|p| p.fate)
            .collect::<Vec<_>>(),
        [Fate::Pending, Fate::Pending, Fate::Pending],
        "lost carry_from with non-empty valid since must still fail closed for covered and dismissed priors"
    );

    // Case 2: incomplete rescan with BOTH empty `from` and empty `carry_from` fails closed.
    let mut rec_empty = crate::chain::record("/r", "main", &head, 2, covered_and_dismissed_rows());
    rec_empty.incomplete = true;
    rec_empty.from = String::new();
    rec_empty.carry_from = String::new();
    let mut chain_empty = Chain::default();
    super::join::join(
        d,
        &mut chain_empty,
        crate::chain::Prior {
            dir: d.join("r2d"),
            record: rec_empty,
            joined: false,
            asked_from: None,
        },
        0,
    );
    assert_eq!(
        chain_empty.prior.as_ref().unwrap().carry_from,
        crate::rereview::CarryFrom::Uncheckable
    );
    assert_eq!(
        chain_empty
            .priors
            .iter()
            .map(|p| p.fate)
            .collect::<Vec<_>>(),
        [Fate::Pending, Fate::Pending, Fate::Pending],
        "incomplete rescan with empty from and carry_from must fail closed rather than use record.head"
    );
}

#[test]
fn no_meeting_and_unrelated_carry_from_fail_closed_for_covered_and_dismissed_priors() {
    let (t, c1) = repo();
    let d = t.path();
    let ts = "2026-05-06T12:00:00+0000";

    // Merge an unrelated root `u1` into `main` so both `c1` and `u1` are ancestors of HEAD
    // with no common ancestor (`git merge-base c1 u1` fails).
    git(d, ts, &["checkout", "--orphan", "unrelated"]);
    git(d, ts, &["rm", "-rfq", "."]);
    std::fs::create_dir_all(d.join("src")).unwrap();
    std::fs::write(d.join("src/unrelated.rs"), "pub fn u() {}\n").unwrap();
    git(d, ts, &["add", "."]);
    git(d, ts, &["commit", "-qm", "unrelated root"]);
    let u1 = git(d, ts, &["rev-parse", "HEAD"]);
    git(d, ts, &["checkout", "-q", "main"]);
    git(
        d,
        ts,
        &[
            "merge",
            "-q",
            "--allow-unrelated-histories",
            "-m",
            "merge unrelated",
            &u1,
        ],
    );
    let head = git(d, ts, &["rev-parse", "HEAD"]);

    // Case 1: NO_MEETING clears `since` (`record.from = c1`, `asked_from = Some(u1)`, `carry_from = ""`).
    let mut rec_nm = crate::chain::record("/r", "main", &head, 2, covered_and_dismissed_rows());
    rec_nm.incomplete = true;
    rec_nm.from = c1.clone();
    let mut chain_nm = Chain::default();
    super::join::join(
        d,
        &mut chain_nm,
        crate::chain::Prior {
            dir: d.join("r2-nm"),
            record: rec_nm,
            joined: true,
            asked_from: Some(u1.clone()),
        },
        0,
    );
    assert_eq!(
        chain_nm.prior.as_ref().unwrap().carry_from,
        crate::rereview::CarryFrom::Uncheckable
    );
    assert_eq!(
        chain_nm.priors.iter().map(|p| p.fate).collect::<Vec<_>>(),
        [Fate::Pending, Fate::Pending, Fate::Pending],
        "NO_MEETING clearing since must fail closed for covered, rejected, and justified priors"
    );

    // Case 2: unrelated valid ancestors `record.from = c1` and `record.carry_from = u1`.
    let mut rec_unrel = crate::chain::record("/r", "main", &head, 2, covered_and_dismissed_rows());
    rec_unrel.incomplete = true;
    rec_unrel.from = c1;
    rec_unrel.carry_from = u1;
    let mut chain_unrel = Chain::default();
    super::join::join(
        d,
        &mut chain_unrel,
        crate::chain::Prior {
            dir: d.join("r2-unrel"),
            record: rec_unrel,
            joined: false,
            asked_from: None,
        },
        0,
    );
    assert_eq!(
        chain_unrel.prior.as_ref().unwrap().carry_from,
        crate::rereview::CarryFrom::Uncheckable
    );
    assert_eq!(
        chain_unrel
            .priors
            .iter()
            .map(|p| p.fate)
            .collect::<Vec<_>>(),
        [Fate::Pending, Fate::Pending, Fate::Pending],
        "unmergeable (since, carry_from) must fail closed for both covered and dismissed priors"
    );
}

#[test]
fn fold_base_propagates_git_errors_and_notes_unrelated_histories() {
    let (t, c1) = repo();
    let d = t.path();
    let ts = "2026-05-06T12:00:00+0000";

    // Option-like ref and unknown object must propagate as Err rather than silently returning acc.
    assert!(matches!(
        super::fold_base(d, &c1, "--bad"),
        Err(crate::git::GitError::NotACommit { .. })
    ));
    assert!(matches!(
        super::fold_base(d, &c1, "0000000000000000000000000000000000000000"),
        Err(crate::git::GitError::Failed { .. })
    ));
    let non_git = tempfile::tempdir().unwrap();
    super::fold_base(non_git.path(), &c1, "HEAD").unwrap_err();

    // Unrelated histories merged into HEAD: fold_base returns Ok(None) and rescan_diff notes it.
    git(d, ts, &["checkout", "--orphan", "unrelated"]);
    git(d, ts, &["rm", "-rfq", "."]);
    std::fs::create_dir_all(d.join("src")).unwrap();
    std::fs::write(d.join("src/unrelated.rs"), "pub fn u() {}\n").unwrap();
    git(d, ts, &["add", "."]);
    git(d, ts, &["commit", "-qm", "unrelated root"]);
    let u1 = git(d, ts, &["rev-parse", "HEAD"]);
    git(d, ts, &["checkout", "-q", "main"]);
    git(
        d,
        ts,
        &[
            "merge",
            "-q",
            "--allow-unrelated-histories",
            "-m",
            "merge unrelated",
            &u1,
        ],
    );
    git(d, ts, &["update-ref", "-d", "refs/remotes/origin/main"]);

    assert_eq!(super::fold_base(d, &c1, &u1).unwrap(), None);

    let branch = crate::git::read_diff(d, Some(&c1), None).unwrap();
    let mut chain = Chain {
        base: branch.base.clone(),
        rescan: Some("forced".into()),
        prior: Some(crate::rereview::PriorRun {
            head: u1.clone(),
            since: u1.clone(),
            ..crate::rereview::PriorRun::default()
        }),
        ..Chain::default()
    };
    let cancel = crate::cancel::Cancel::default();
    let (diff, scope, note) = super::rescan_diff(d, &mut chain, branch, true, &cancel).unwrap();
    assert_eq!(scope, crate::prompts::ReScope::Fixes);
    assert_eq!(chain.base, diff.base);
    let prior = chain.prior.as_ref().unwrap();
    assert_eq!(prior.since, diff.merge_base);
    assert_eq!(
        prior.carry_from,
        crate::rereview::CarryFrom::Commit(u1.clone()),
        "rescan_diff must promote prev_carry when fallback differs from diff.merge_base"
    );
    let note = note.expect("expected degraded note on no-trunk fallback");
    assert!(
        note.contains(&u1) && note.contains("no common ancestor"),
        "expected unrelated base note: {note}"
    );
    assert_eq!(
        note.matches(&u1).count(),
        1,
        "unfolded commit must be deduplicated in note: {note}"
    );
}

mod periodic;
