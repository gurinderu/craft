//! The names of a run past a restart marker that gave way to rounds off `HEAD`'s history: those
//! rounds' own, then what the marker kept, each round once and none their chains have already
//! named or judged again (realm @nick/craft, node #1059).

use std::path::{Path, PathBuf};

use super::{NotCarried, named};
use crate::chain::Prior;
use crate::state;

/// What a run names of `rounds`, off `HEAD`'s history and newest first, and of the restart `marker`
/// that gave way to them, when one did: each round's open findings and what it kept itself, then
/// the marker's names as the last of their `earlier`, or alone when the rounds have none.
///
/// A round is named once, by its run directory: as its own record has it, else as the later
/// started of those that kept it found it. What a newer round or one of its chain has named, or
/// built on as it stands, is not named again: read from what those runs did, not from when they
/// ran, since a `fresh` delta steps over the marker (`chain::locate`) and says nothing of it.
pub(super) fn names(rounds: &[Prior], marker: Option<&Prior>) -> Option<NotCarried> {
    let mut all = Named::default();
    for round in rounds {
        all.take_round(round);
    }
    if let Some(marker) = marker {
        all.take_marker(marker, rounds);
    }
    all.names.into_iter().rev().fold(None, |earlier, (n, _)| {
        Some(NotCarried {
            earlier: earlier.map(Box::new),
            ..n
        })
    })
}

/// The names taken so far, and what the runs they were taken from accounted for.
#[derive(Default)]
struct Named {
    /// Each summary, with the start of the run it was taken from.
    names: Vec<(NotCarried, u64)>,
    /// The summaries those runs named, down their chains.
    told: Vec<NotCarried>,
    /// The rounds they were built on: the run directory, and when the run building on it started.
    built: Vec<(String, u64)>,
}

impl Named {
    /// Takes `round`'s names, unless a newer round was built on it as it stands now.
    fn take_round(&mut self, round: &Prior) {
        let own = round.dir.display().to_string();
        if !self.built_on(&own, round.record.finished_at_ms) {
            let mine = listed(named(round).map(|(n, _)| n));
            // A newer round's summary of this one gives way to its own record, filed since.
            if !mine.iter().any(|n| n.run == own && self.told.contains(n)) {
                self.names.retain(|(n, _)| n.run != own);
            }
            for n in mine {
                if !self.names.iter().any(|(a, _)| a.run == n.run) && !self.told.contains(&n) {
                    self.names.push((n, round.record.order()));
                }
            }
        }
        self.walk(&round.dir);
    }

    /// Takes what `marker` kept of any round but `rounds`, whose own records were taken.
    fn take_marker(&mut self, marker: &Prior, rounds: &[Prior]) {
        let at = marker.record.order();
        let mut kept = listed(marker.record.not_carried.clone());
        kept.retain(|n| !rounds.iter().any(|r| r.dir.display().to_string() == n.run));
        for n in kept {
            if let Some(same) = self.names.iter_mut().find(|(a, _)| a.run == n.run) {
                if at > same.1 {
                    *same = (n, at);
                }
            } else if !self.told.contains(&n) && !self.built_on(&n.run, at) {
                self.names.push((n, at));
            }
        }
    }

    /// Whether a run started since `filed` was built on the round in `run`, so its own round
    /// carries what that one left open.
    fn built_on(&self, run: &str, filed: u64) -> bool {
        self.built
            .iter()
            .any(|(dir, at)| dir == run && *at >= filed)
    }

    /// Reads what the run in `dir` and the runs its chain is built on named, by their saved
    /// states; it ends at the first one that cannot be read, so what is not known to be named is
    /// named.
    fn walk(&mut self, dir: &Path) {
        let mut seen: Vec<PathBuf> = Vec::new();
        let mut next = Some(dir.to_path_buf());
        while let Some(dir) = next.take().filter(|d| !seen.contains(d)) {
            let Ok(run) = state::load(&dir) else { break };
            self.told.extend(listed(run.chain.not_carried));
            if let Some(prior) = run.chain.prior {
                next = Some(PathBuf::from(&prior.dir));
                self.built.push((prior.dir, run.chain.started_at_ms));
            }
            seen.push(dir);
        }
    }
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
        let late = [round("/late", 10, 1, Some(kept("/k", 2, None)))];
        assert_eq!(
            shown(names(&late, Some(&marker))),
            of(&[("/late", 1), ("/k", 2), ("/m1", 3), ("/m2", 4)])
        );
        assert_eq!(shown(names(&late, None)), of(&[("/late", 1), ("/k", 2)]));
        let clean = [round("/late", 10, 0, None)];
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
                shown(names(&[late], Some(&marker))),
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
        let late = |open| shown(names(&[round("/late", 10, open, None)], Some(&marker)));
        assert_eq!(late(0), of(&[("/a", 1), ("/b", 3)]));
        assert_eq!(late(4), of(&[("/late", 4), ("/a", 1), ("/b", 3)]));
    }

    /// Saves in `dir` the state of a run started at `at` that named `not_carried` and was built on
    /// the round in `prior`.
    fn save(dir: &Path, at: u64, not_carried: Option<NotCarried>, prior: Option<&Path>) {
        let mut s: state::RunState = serde_json::from_value(serde_json::json!({
            "version": state::STATE_VERSION,
            "context": {"repo": "/r", "base": "b", "spec": "", "craftRoot": null, "craftVersion": null, "reReview": "first"},
            "diff": {"base": "b", "mergeBase": "b", "head": "h", "dirty": false, "files": [], "stat": "", "log": ""},
            "tracks": [], "light": false, "phase": "done", "tasks": [],
            "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
            "findings": [], "settled": [], "notes": [], "notRun": []
        }))
        .unwrap();
        s.chain.started_at_ms = at;
        s.chain.not_carried = not_carried;
        s.chain.prior = prior.map(|p| PriorRun {
            dir: p.display().to_string(),
            ..PriorRun::default()
        });
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join("state.json"), serde_json::to_string(&s).unwrap()).unwrap();
    }

    /// The round in `dir`, started at `at` and filed at `filed`, with `open` open findings.
    fn filed(dir: &str, (at, filed): (u64, u64), open: usize) -> Prior {
        let mut p = round(dir, at, open, None);
        p.record.finished_at_ms = filed;
        p
    }

    /// Of two late rounds the older is named after the newer, unless the newer was built on it as
    /// filed: filed again since that run started, it is named beside it.
    #[test]
    fn an_older_late_round_is_named_unless_the_newer_was_built_on_it_as_it_stands() {
        let runs = tempfile::tempdir().unwrap();
        let (a, b) = (runs.path().join("a"), runs.path().join("b"));
        let (at, bt) = (a.display().to_string(), b.display().to_string());
        let both = |a_filed| {
            let rounds = [filed(&bt, (30, 40), 1), filed(&at, (10, a_filed), 2)];
            shown(names(&rounds, None))
        };
        save(&b, 30, None, None);
        assert_eq!(both(20), of(&[(&bt, 1), (&at, 2)]), "none saw the other");
        save(&b, 30, None, Some(&a));
        assert_eq!(both(29), of(&[(&bt, 1)]));
        assert_eq!(both(30), of(&[(&bt, 1)]));
        assert_eq!(both(31), of(&[(&bt, 1), (&at, 2)]));
    }

    /// A newer round's summary of an older late one gives way to that round's own record filed
    /// since, though it closed every finding; one that still stands is not named twice.
    #[test]
    fn an_older_late_rounds_own_record_outlives_a_newer_ones_summary_of_it() {
        let runs = tempfile::tempdir().unwrap();
        let b = runs.path().join("b");
        let bt = b.display().to_string();
        let (mut kept, _) = named(&round("/a", 10, 2, None)).unwrap();
        save(&b, 30, Some(kept.clone()), None);
        kept.earlier = Some(Box::new(self::kept("/k", 5, None)));
        let shown = |open| {
            let newer = round(&bt, 30, 1, Some(kept.clone()));
            shown(names(&[newer, round("/a", 10, open, None)], None))
        };
        assert_eq!(shown(2), of(&[(&bt, 1), ("/a", 2), ("/k", 5)]));
        assert_eq!(shown(3), of(&[(&bt, 1), ("/k", 5), ("/a", 3)]));
        assert_eq!(shown(0), of(&[(&bt, 1), ("/k", 5)]));
    }

    /// A finished newer round keeps no name; what it named of an older late round, and of a round
    /// that one still keeps, is not named again while it stands.
    #[test]
    fn what_a_newer_late_round_named_is_not_named_again_from_an_older_one() {
        let runs = tempfile::tempdir().unwrap();
        let b = runs.path().join("b");
        let bt = b.display().to_string();
        let older = |open| round("/a", 10, open, Some(kept("/k", 5, None)));
        save(&b, 30, named(&older(2)).map(|(n, _)| n), None);
        let shown = |open| shown(names(&[round(&bt, 30, 1, None), older(open)], None));
        assert_eq!(shown(2), of(&[(&bt, 1)]));
        assert_eq!(shown(3), of(&[(&bt, 1), ("/a", 3)]));
    }

    /// A round two late ones both kept is named once, as the newer found it.
    #[test]
    fn a_round_two_late_ones_kept_is_named_once() {
        let late = |run, at, open| round(run, at, 1, Some(kept("/k", open, None)));
        assert_eq!(
            shown(names(&[late("/b", 30, 2), late("/a", 10, 5)], None)),
            of(&[("/b", 1), ("/k", 2), ("/a", 1)])
        );
    }

    /// What the marker kept is left out when the late round's chain named it as it stands or was
    /// built on it since the marker, and named when that is not known: another summary of the same
    /// round, a chain built on it before, a state that cannot be read.
    #[test]
    fn what_a_marker_kept_is_named_unless_the_late_rounds_chain_accounts_for_it() {
        let runs = tempfile::tempdir().unwrap();
        let late = runs.path().join("late");
        let rounds = [round(&late.display().to_string(), 30, 0, None)];
        let marker = round("/m", 20, 0, Some(kept("/a", 2, None)));
        let shown = || shown(names(&rounds, Some(&marker)));
        save(&late, 30, Some(kept("/a", 2, None)), None);
        assert!(shown().is_empty());
        save(&late, 30, Some(kept("/a", 1, None)), None);
        assert_eq!(shown(), of(&[("/a", 2)]), "another summary of it");
        for (at, named) in [(19, 1), (20, 0), (21, 0)] {
            save(&late, at, None, Some(Path::new("/a")));
            assert_eq!(shown().len(), named, "built on it at {at}");
        }
        save(&late, 30, Some(kept("/a", 2, None)), None);
        std::fs::write(late.join("state.json"), "{").unwrap();
        assert_eq!(shown(), of(&[("/a", 2)]), "an unreadable state");
    }

    /// A run directory used again can close a loop of priors: the walk still ends, with what every
    /// run in it named; an unreadable state ends it too.
    #[test]
    fn the_walk_of_a_chain_ends_at_a_loop_and_at_an_unreadable_state() {
        let runs = tempfile::tempdir().unwrap();
        let (a, b) = (runs.path().join("a"), runs.path().join("b"));
        save(&a, 1, Some(kept("/x", 1, None)), Some(&b));
        save(&b, 1, Some(kept("/y", 1, None)), Some(&a));
        let told = |dir: &Path| {
            let mut all = Named::default();
            all.walk(dir);
            all.told
        };
        assert_eq!(told(&a), [kept("/x", 1, None), kept("/y", 1, None)]);
        std::fs::write(b.join("state.json"), "{").unwrap();
        assert_eq!(told(&a), [kept("/x", 1, None)]);
        assert!(told(&b).is_empty());
    }
}
