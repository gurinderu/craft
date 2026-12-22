//! The periodic re-read (`fullEvery`) marks its round periodic, which the step's start runs light;
//! another reason to read the whole diff again keeps its own reason and the depth asked (realm
//! @nick/craft, node #1057).

use std::path::Path;

use super::{git, repo};
use crate::chain::{Prior, RoundRecord, record};
use crate::rereview::Chain;

const TS: &str = "2026-05-06T12:00:00+0000";

/// The chain a run builds on `rec` in `d` with `full_every`.
fn joined(d: &Path, rec: RoundRecord, full_every: u32) -> Chain {
    let mut chain = Chain::default();
    super::super::join::join(
        d,
        &mut chain,
        Prior {
            dir: d.join("r"),
            record: rec,
            joined: false,
            asked_from: None,
        },
        full_every,
    );
    chain
}

#[test]
fn a_periodic_round_is_marked_periodic_and_its_reason_says_it_reads_light() {
    let (t, _) = repo();
    let d = t.path();
    let head = git(d, TS, &["rev-parse", "HEAD"]);
    for (prior, every) in [(1, 2), (2, 3)] {
        let chain = joined(d, record("/r", "main", &head, prior, Vec::new()), every);
        assert_eq!(chain.round, every);
        assert!(
            chain.periodic,
            "round {every} of fullEvery={every} is the periodic re-read"
        );
        let why = chain.rescan.unwrap_or_default();
        assert!(
            why.contains(&format!("fullEvery={every}")) && why.contains("at light depth"),
            "{why}"
        );
    }
}

#[test]
fn a_whole_re_read_asked_for_every_round_is_an_explicit_ask_not_a_period() {
    let (t, _) = repo();
    let d = t.path();
    let head = git(d, TS, &["rev-parse", "HEAD"]);
    let chain = joined(d, record("/r", "main", &head, 1, Vec::new()), 1);
    assert!(
        !chain.periodic,
        "fullEvery=1 keeps the depth asked (realm @nick/craft, node #1057)"
    );
    let why = chain.rescan.unwrap_or_default();
    assert!(why.contains("fullEvery=1"), "{why}");
    assert!(!why.contains("light"), "{why}");
}

#[test]
fn a_round_off_the_period_or_with_no_period_is_not_periodic() {
    let (t, _) = repo();
    let d = t.path();
    let head = git(d, TS, &["rev-parse", "HEAD"]);
    for every in [3, 0] {
        let chain = joined(d, record("/r", "main", &head, 1, Vec::new()), every);
        assert!(!chain.periodic, "fullEvery={every}");
        assert_eq!(chain.rescan, None, "fullEvery={every}");
    }
}

#[test]
fn an_incomplete_prior_over_the_whole_branch_keeps_its_reason_and_the_depth_asked_on_a_periodic_round()
 {
    let (t, _) = repo();
    let d = t.path();
    let head = git(d, TS, &["rev-parse", "HEAD"]);
    git(d, TS, &["checkout", "-q", "--orphan", "elsewhere"]);
    git(d, TS, &["commit", "-qm", "elsewhere"]);
    let lost = git(d, TS, &["rev-parse", "HEAD"]);
    git(d, TS, &["checkout", "-q", "main"]);
    let mut rec = record("/r", "main", &head, 1, Vec::new());
    rec.incomplete = true;
    rec.from = lost;
    let chain = joined(d, rec, 2);
    assert!(
        !chain.periodic,
        "the whole diff is read again because the prior never finished it, not because of the period"
    );
    assert_eq!(
        chain.rescan.as_deref(),
        Some(
            "the prior round ended INCOMPLETE over the whole branch, so the whole diff is read again"
        )
    );
}
