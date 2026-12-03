//! What git shows of a record's intent, read with no model (realm @nick/craft, node #874): whether
//! the pull request its `Links:` names is merged on the trunk and when, the release tags holding
//! that merge, and whether its scope changed since the merge or the decision date (nodes #676,
//! #682). A lens checks a record's intent only against this line; one the history cannot show
//! sets nothing aside.

use std::path::Path;
use std::time::Duration;

use craft_store::git::Probe;
use serde::{Deserialize, Serialize};

use super::PriorDecision;
use super::anchor::Repo;
use super::apply::Scope;
use crate::git;

#[cfg(test)]
pub(in crate::memory) mod tests;

/// How long one history probe may take: a `git tag --contains` over a large repository is slow.
const BOUND: Duration = craft_store::git::BOUND;
/// How many of the release tags holding a merge the line names.
const TAGS_NAMED: usize = 3;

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
pub(super) fn of_all(repo: &Path, ds: &[&PriorDecision], scope: &Scope) -> Vec<History> {
    let run = |args: &[&str]| craft_store::git::bounded("git", args, repo, BOUND);
    let shallow =
        matches!(run(&["rev-parse", "--is-shallow-repository"]), Probe::Said(s) if s == "true");
    let r = Repo::new(repo);
    ds.iter().map(|d| of(&r, d, scope, shallow, &run)).collect()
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
    let merge = match git::merge_of(repo.path, tip, n) {
        Err(_) => return History::unknown("git failed reading the trunk"),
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

/// The release tags `listed` (one a line, oldest first), as the line says them.
fn tagged(listed: &str) -> String {
    let tags: Vec<&str> = listed
        .lines()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .collect();
    match tags.as_slice() {
        [] => "in no release tag".into(),
        [first, ..] if tags.len() > TAGS_NAMED => format!(
            "first in release tag {first} ({} tags hold it: {} …)",
            tags.len(),
            tags.iter()
                .take(TAGS_NAMED)
                .copied()
                .collect::<Vec<_>>()
                .join(", ")
        ),
        [first, ..] => format!("first in release tag {first} (held by {})", tags.join(", ")),
    }
}

/// Whether `d`'s scope changed, as its scope check observed it, since `base`.
fn changed(d: &PriorDecision, scope: &Scope, base: &str) -> String {
    if scope.unchanged.contains(&d.id) {
        format!("scope unchanged since {base}")
    } else if scope.between.contains(&d.id) {
        "scope changed on the trunk outside the pull request before its merge".into()
    } else if scope.missing.contains(&d.id) {
        "whether the scope changed could not be checked".into()
    } else {
        format!("scope changed since {base}")
    }
}
