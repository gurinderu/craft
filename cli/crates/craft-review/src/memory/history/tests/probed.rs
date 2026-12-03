use craft_store::git::Probe;

use super::{linked, merged_repo};
use crate::memory::anchor::Repo;
use crate::memory::history::{History, of};
use crate::memory::priors::scope_check_on;

/// [`of`] over the fixture with `run` answering every bounded probe.
fn probed(run: &dyn Fn(&[&str]) -> Probe) -> History {
    let (t, _) = merged_repo();
    let d = linked("owner/repo", 5);
    let scope = scope_check_on(t.path(), &[&d], "2026-06-01");
    of(&Repo::new(t.path()), &d, &scope, false, run)
}

#[test]
fn a_tag_lookup_that_times_out_shows_nothing() {
    let h = probed(&|args: &[&str]| {
        if args.first() == Some(&"tag") {
            Probe::TimedOut
        } else {
            Probe::Said("2026-05-02".into())
        }
    });
    assert_eq!(h, History::unknown("`git tag --contains` timed out"));
}

#[test]
fn a_tag_lookup_or_a_dating_that_fails_shows_nothing() {
    let tags = probed(&|args: &[&str]| {
        if args.first() == Some(&"tag") {
            Probe::Failed
        } else {
            Probe::Said("2026-05-02".into())
        }
    });
    assert_eq!(tags, History::unknown("git failed listing the tags"));
    let dated = probed(&|_: &[&str]| Probe::TimedOut);
    assert_eq!(dated, History::unknown("git could not date the merge"));
}
