//! The period (`fullEvery`) is marked on the round it falls on, and lowers the depth asked only when
//! it is why a finished prior's whole diff is read again (realm @nick/craft, node #1057).

use std::path::Path;

use super::{git, repo};
use crate::chain::{Prior, RoundRecord, record};
use crate::prompts::ReScope;
use crate::rereview::{Chain, PriorRun};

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
fn the_period_is_marked_on_the_round_it_falls_on_and_on_no_other() {
    let (t, _) = repo();
    let d = t.path();
    let head = git(d, TS, &["rev-parse", "HEAD"]);
    for (prior, every, period) in [(1, 2, 2), (2, 3, 3), (1, 1, 1), (1, 3, 0), (1, 0, 0)] {
        let chain = joined(d, record("/r", "main", &head, prior, Vec::new()), every);
        assert_eq!(
            chain.period,
            period,
            "round {} of fullEvery={every}",
            prior + 1
        );
        assert!(
            !chain.periodic && chain.rescan.is_none(),
            "the scope decides"
        );
    }
}

#[test]
fn an_incomplete_prior_over_the_whole_branch_keeps_its_reason_on_the_period() {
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
    assert_eq!(
        chain.rescan.as_deref(),
        Some(
            "the prior round ended INCOMPLETE over the whole branch, so the whole diff is read again"
        )
    );
    assert!(!chain.lowers_depth(ReScope::Rescan));
}

/// A chain the period read whole (`periodic`) with `fullEvery` = `period` after a prior that
/// finished or not.
fn chain(periodic: bool, period: u32, incomplete: Option<bool>) -> Chain {
    Chain {
        periodic,
        period,
        prior: incomplete.map(|incomplete| PriorRun {
            incomplete,
            ..PriorRun::default()
        }),
        ..Chain::default()
    }
}

#[test]
fn only_the_periods_whole_read_after_a_finished_round_lowers_the_depth() {
    assert!(chain(true, 2, Some(false)).lowers_depth(ReScope::Rescan));
    assert!(chain(true, 3, Some(false)).lowers_depth(ReScope::Rescan));
    let kept = [
        (chain(true, 1, Some(false)), ReScope::Rescan, "fullEvery=1"),
        (
            chain(false, 2, Some(false)),
            ReScope::Rescan,
            "another reason came first, or HEAD has not moved",
        ),
        (
            chain(true, 2, Some(false)),
            ReScope::Fixes,
            "fell back to the fix commits",
        ),
        (
            chain(true, 2, Some(true)),
            ReScope::Rescan,
            "the prior did not finish",
        ),
        (chain(true, 2, None), ReScope::Rescan, "no prior"),
    ];
    for (c, scope, why) in kept {
        assert!(!c.lowers_depth(scope), "{why}");
    }
}
