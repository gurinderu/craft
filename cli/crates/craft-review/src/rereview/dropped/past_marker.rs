//! The names of a run past a restart marker that gave way to a round off `HEAD`'s history: that
//! round's own, then what the marker kept, each round once and none its chain has already named
//! (realm @nick/craft, node #1059).

use std::path::{Path, PathBuf};

use super::{NotCarried, named};
use crate::chain::Prior;
use crate::state;

/// What a run names of `round`, off `HEAD`'s history, and of the restart `marker` that gave way to
/// it, when one did: the round's open findings and what it kept itself, then the marker's names as
/// the last of their `earlier`, or alone when the round has none.
///
/// A round is named once, by its run directory, where it first stands: `round` itself as its own
/// record has it, one both kept as the later started of the two found it. A summary `round` or a
/// round of its chain has named is not named again: read from what those runs named, not from when
/// they ran, since a `fresh` delta steps over the marker (`chain::locate`) and says nothing of it.
pub(super) fn names(round: &Prior, marker: Option<&Prior>) -> Option<NotCarried> {
    let mut all = listed(named(round).map(|(n, _)| n));
    let kept = listed(marker.and_then(|m| m.record.not_carried.clone()));
    let marker_later = marker.is_some_and(|m| m.record.order() > round.record.order());
    let own = round.dir.display().to_string();
    let told = if kept.is_empty() {
        Vec::new()
    } else {
        told(&round.dir)
    };
    for n in kept.into_iter().filter(|n| n.run != own) {
        if let Some(same) = all.iter_mut().find(|a| a.run == n.run) {
            if marker_later {
                *same = n;
            }
        } else if !told.contains(&n) {
            all.push(n);
        }
    }
    all.into_iter().rev().fold(None, |earlier, n| {
        Some(NotCarried {
            earlier: earlier.map(Box::new),
            ..n
        })
    })
}

/// The summaries of `n`, outermost first, each without its `earlier`.
fn listed(n: Option<NotCarried>) -> Vec<NotCarried> {
    let mut next = n;
    std::iter::from_fn(|| {
        let mut n = next.take()?;
        next = n.earlier.take().map(|e| *e);
        Some(n)
    })
    .collect()
}

/// The summaries the run in `dir` and the runs its chain is built on named, by their saved states;
/// it ends at the first one that cannot be read, so what is not known to be named is named.
fn told(dir: &Path) -> Vec<NotCarried> {
    let mut out = Vec::new();
    let mut seen: Vec<PathBuf> = Vec::new();
    let mut next = Some(dir.to_path_buf());
    while let Some(dir) = next.take().filter(|d| !seen.contains(d)) {
        let Ok(run) = state::load(&dir) else { break };
        out.extend(listed(run.chain.not_carried));
        next = run.chain.prior.map(|p| PathBuf::from(p.dir));
        seen.push(dir);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chain::{RoundRecord, record};
    use crate::ledger::LedgerRow;
    use crate::rereview::PriorRun;

    /// A summary of the round in `run` with `open` findings, still keeping `earlier`.
    fn kept(run: &str, open: usize, earlier: Option<NotCarried>) -> NotCarried {
        NotCarried {
            run: run.into(),
            round: 1,
            open,
            earlier: earlier.map(Box::new),
            ..NotCarried::default()
        }
    }

    /// The round in `run`, started at `at`, with `open` open findings and what it kept.
    fn round(run: &str, at: u64, open: usize, not_carried: Option<NotCarried>) -> Prior {
        let row = LedgerRow {
            disposition: "open".into(),
            ..LedgerRow::default()
        };
        Prior {
            dir: run.into(),
            record: RoundRecord {
                started_at_ms: at,
                not_carried,
                ..record("/r", "main", "h", 1, vec![row; open])
            },
            joined: false,
            asked_from: None,
        }
    }

    /// The run directories and counts named, outermost first.
    fn shown(n: Option<NotCarried>) -> Vec<(String, usize)> {
        listed(n).into_iter().map(|n| (n.run, n.open)).collect()
    }

    fn of(all: &[(&str, usize)]) -> Vec<(String, usize)> {
        all.iter().map(|(r, n)| ((*r).to_owned(), *n)).collect()
    }

    /// The round's own findings, what it kept, then the marker's whole chain; each side alone when
    /// the other has none.
    #[test]
    fn the_markers_names_end_the_rounds() {
        let theirs = || Some(kept("/m1", 3, Some(kept("/m2", 4, None))));
        let marker = round("/m", 20, 0, theirs());
        let late = round("/late", 10, 1, Some(kept("/k", 2, None)));
        assert_eq!(
            shown(names(&late, Some(&marker))),
            of(&[("/late", 1), ("/k", 2), ("/m1", 3), ("/m2", 4)])
        );
        assert_eq!(shown(names(&late, None)), of(&[("/late", 1), ("/k", 2)]));
        let clean = round("/late", 10, 0, None);
        assert_eq!(names(&clean, Some(&marker)), theirs());
        assert_eq!(names(&clean, Some(&round("/m", 20, 0, None))), None);
        assert_eq!(names(&clean, None), None);
    }

    /// A round both kept is named once, where it first stands, as the later started of the two
    /// found it.
    #[test]
    fn a_round_both_kept_is_named_once_as_the_later_found_it() {
        let marker = round(
            "/m",
            20,
            0,
            Some(kept("/a", 1, Some(kept("/both", 5, None)))),
        );
        for (at, open) in [(10, 5), (20, 2), (30, 2)] {
            let late = round("/late", at, 1, Some(kept("/both", 2, None)));
            assert_eq!(
                shown(names(&late, Some(&marker))),
                of(&[("/late", 1), ("/both", open), ("/a", 1)]),
                "started at {at}"
            );
        }
    }

    /// What the marker kept of the late round itself gives way to that round's own record, from
    /// the middle of the chain too, though it closed every finding since.
    #[test]
    fn the_rounds_own_record_outlives_the_markers_summary_of_it() {
        let chain = kept("/a", 1, Some(kept("/late", 2, Some(kept("/b", 3, None)))));
        let marker = round("/m", 20, 0, Some(chain));
        let late = |open| shown(names(&round("/late", 10, open, None), Some(&marker)));
        assert_eq!(late(0), of(&[("/a", 1), ("/b", 3)]));
        assert_eq!(late(4), of(&[("/late", 4), ("/a", 1), ("/b", 3)]));
    }

    /// A run directory used again can close a loop of priors: the walk still ends, with what every
    /// run in it named; an unreadable state ends it too.
    #[test]
    fn the_walk_of_a_chain_ends_at_a_loop_and_at_an_unreadable_state() {
        let runs = tempfile::tempdir().unwrap();
        let (a, b) = (runs.path().join("a"), runs.path().join("b"));
        for (dir, prior, run) in [(&a, &b, "/x"), (&b, &a, "/y")] {
            std::fs::create_dir(dir).unwrap();
            let mut s: state::RunState = serde_json::from_value(serde_json::json!({
                "version": state::STATE_VERSION,
                "context": {"repo": "/r", "base": "b", "spec": "", "craftRoot": null, "craftVersion": null, "reReview": "first"},
                "diff": {"base": "b", "mergeBase": "b", "head": "h", "dirty": false, "files": [], "stat": "", "log": ""},
                "tracks": [], "light": false, "phase": "done", "tasks": [],
                "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
                "findings": [], "settled": [], "notes": [], "notRun": []
            }))
            .unwrap();
            s.chain.not_carried = Some(kept(run, 1, None));
            s.chain.prior = Some(PriorRun {
                dir: prior.display().to_string(),
                ..PriorRun::default()
            });
            std::fs::write(dir.join("state.json"), serde_json::to_string(&s).unwrap()).unwrap();
        }
        assert_eq!(told(&a), [kept("/x", 1, None), kept("/y", 1, None)]);
        std::fs::write(b.join("state.json"), "{").unwrap();
        assert_eq!(told(&a), [kept("/x", 1, None)]);
        assert!(told(&b).is_empty());
    }
}
