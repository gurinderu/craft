//! What git shows of a record's intent, read with no model (realm @nick/craft, node #874): whether
//! the pull request its `Links:` names is merged on the trunk and when, the tags holding
//! that merge, and whether its scope changed since the merge or the decision date (nodes #676,
//! #682). A lens checks a record's intent only against this line; one the history cannot show
//! sets nothing aside.

use std::cell::Cell;
use std::time::Duration;

use craft_store::git::Probe;
use serde::{Deserialize, Serialize};

use super::PriorDecision;
use super::anchor::Repo;
use super::apply::Scope;
use line::{changed, tagged};
use merge::merge_on;

mod line;
mod merge;
#[cfg(test)]
pub(in crate::memory) mod tests;

/// How long one history probe may take: a `git tag --contains` over a large repository is slow.
const BOUND: Duration = craft_store::git::BOUND;

/// A record's history line, and whether it shows anything: `known` false when it cannot (no
/// `Links:`, a shallow clone, no trunk, git failing or timing out).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct History {
    pub known: bool,
    pub line: String,
}

impl History {
    fn unknown(why: &str) -> Self {
        Self {
            known: false,
            line: format!("History: unknown — {why}"),
        }
    }

    fn known(line: &str) -> Self {
        Self {
            known: true,
            line: format!("History: {line}"),
        }
    }
}

/// One bounded git command in a repository, run as its arguments say.
pub(super) type Run<'a> = &'a dyn Fn(&[&str]) -> Probe;

/// The history of each of `ds` in `repo`, `scope` their scope check.
pub(super) fn of_all(repo: &Repo<'_>, ds: &[&PriorDecision], scope: &Scope) -> Vec<History> {
    let bounded = |args: &[&str]| craft_store::git::bounded("git", args, repo.path, BOUND);
    of_all_by(repo, ds, scope, &bounded)
}

/// [`of_all`] with `raw` its git, each call bounded.
pub(super) fn of_all_by(
    repo: &Repo<'_>,
    ds: &[&PriorDecision],
    scope: &Scope,
    raw: Run<'_>,
) -> Vec<History> {
    let gave_up = Cell::new(false);
    let run = tags_once_slow(raw, &gave_up);
    let shallow =
        matches!(run(&["rev-parse", "--is-shallow-repository"]), Probe::Said(s) if s == "true");
    ds.iter()
        .map(|d| of(repo, d, scope, shallow, &run))
        .collect()
}

/// `run`, giving up on the tag lookups for the rest of the run once one timed out (`gave_up`): a
/// repository slow to list them is slow for every record, and each lookup would spend its bound.
pub(super) fn tags_once_slow<'a>(
    run: Run<'a>,
    gave_up: &'a Cell<bool>,
) -> impl Fn(&[&str]) -> Probe + 'a {
    move |args: &[&str]| {
        let tags = args.first() == Some(&"tag");
        if tags && gave_up.get() {
            return Probe::TimedOut;
        }
        let p = run(args);
        if tags && p == Probe::TimedOut {
            gave_up.set(true);
        }
        p
    }
}

/// The history of `d` in `repo`, `scope` its scope check, `shallow` whether the clone is one,
/// `run` its bounded git.
pub(super) fn of(
    repo: &Repo<'_>,
    d: &PriorDecision,
    scope: &Scope,
    shallow: bool,
    run: Run<'_>,
) -> History {
    if d.pulls.is_empty() {
        return History::unknown("the record has no `Links:` to a pull request");
    }
    if shallow {
        return History::unknown("a shallow clone holds too little of the trunk to tell");
    }
    let Some(pull) = repo.ours(&d.pulls) else {
        return History::unknown("no pull request it links is of this repository's origin");
    };
    let Some(tip) = repo.trunk() else {
        return History::unknown("no trunk resolves (origin/HEAD, origin/main, origin/master)");
    };
    let n = pull.number;
    let merge = match merge_on(repo, tip, n, run) {
        Err(why) => return History::unknown(why),
        Ok(None) => {
            let since = changed(d, scope, "the decision date");
            return History::known(&format!("PR #{n} has no merge on the trunk; {since}"));
        }
        Ok(Some(c)) => c,
    };
    let Probe::Said(day) = run(&["log", "-1", "--format=%cs", &merge]) else {
        return History::unknown("git could not date the merge");
    };
    let tags = match run(&["tag", "--contains", &merge, "--sort=creatordate"]) {
        Probe::Said(t) => tagged(&t),
        Probe::TimedOut => return History::unknown("`git tag --contains` timed out"),
        Probe::Failed => return History::unknown("git failed listing the tags"),
    };
    let since = changed(d, scope, "the merge");
    History::known(&format!("PR #{n} merged {day}, {tags}; {since}"))
}
