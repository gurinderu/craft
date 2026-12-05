use std::path::Path;

use super::{History, of_all};
use crate::memory::anchor::Repo;
use crate::memory::anchor::tests::repo::{at, commit};
use crate::memory::priors::scope_check_in;
use crate::memory::{PriorDecision, Pull};

mod probed;
mod unknown;

const OPENED: &str = "2026-05-02T10:00:00+0000";
pub(super) const MERGED: &str = "2026-05-02T12:00:00+0000";

/// A trunk on `origin` `https://github.com/Owner/Repo.git` where pull request #5 added
/// `src/a.rs`, merged by a merge commit, `origin/HEAD` naming it; the merge returned.
pub(in crate::memory) fn merged_repo() -> (tempfile::TempDir, String) {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let start = "2026-05-01T08:00:00+0000";
    at(d, start, &["init", "-q", "-b", "main"]);
    at(
        d,
        start,
        &[
            "remote",
            "add",
            "origin",
            "https://github.com/Owner/Repo.git",
        ],
    );
    std::fs::create_dir_all(d.join("src")).unwrap();
    commit(d, "src/root.rs", "0\n", start);
    at(d, OPENED, &["checkout", "-qb", "feat5"]);
    commit(d, "src/a.rs", "a\n", OPENED);
    at(d, MERGED, &["checkout", "-q", "main"]);
    let subject = "Merge pull request #5 from owner/feat5";
    at(
        d,
        MERGED,
        &["merge", "-q", "--no-ff", "-m", subject, "feat5"],
    );
    let merge = at(d, MERGED, &["rev-parse", "HEAD"]);
    at(
        d,
        MERGED,
        &["update-ref", "refs/remotes/origin/main", &merge],
    );
    let head = [
        "symbolic-ref",
        "refs/remotes/origin/HEAD",
        "refs/remotes/origin/main",
    ];
    at(d, MERGED, &head);
    (t, merge)
}

/// A decision on `src/a.rs` linking pull request `n` of `repo`, dated the day of the merge.
pub(in crate::memory) fn linked(repo: &str, n: u64) -> PriorDecision {
    PriorDecision {
        id: format!("decision-{n}"),
        title: "the flag stays off".into(),
        reason: "ships off until the release".into(),
        scope: "src/a.rs".into(),
        when: "2026-05-02".into(),
        pulls: vec![Pull {
            repo: repo.into(),
            number: n,
        }],
        ..PriorDecision::default()
    }
}

pub(super) fn history(dir: &Path, d: &PriorDecision) -> History {
    let repo = Repo::new(dir);
    let scope = scope_check_in(&repo, &[d], "2026-06-01");
    of_all(&repo, &[d], &scope).remove(0)
}

#[test]
fn a_merged_pull_request_in_no_tag_reads_as_merged_untagged_with_its_scope_unchanged() {
    let (t, _) = merged_repo();
    let h = history(t.path(), &linked("owner/repo", 5));
    assert_eq!(
        h,
        History {
            known: true,
            line: "History: PR #5 merged 2026-05-02, in no tag; scope unchanged since the merge"
                .into()
        }
    );
}

#[test]
fn a_tagged_merge_names_the_first_tag_holding_it() {
    let (t, merge) = merged_repo();
    // Every tag is named as it is: a release need not be spelled `vX.Y.Z` (`opencode-v1.0.0`).
    at(t.path(), MERGED, &["tag", "opencode-v1.0.0", &merge]);
    let h = history(t.path(), &linked("owner/repo", 5));
    assert!(h.known, "{h:?}");
    assert!(
        h.line
            .contains("merged 2026-05-02, first in tag opencode-v1.0.0 (held by opencode-v1.0.0)"),
        "{h:?}"
    );
}

#[test]
fn many_tags_are_counted_and_only_the_first_few_named() {
    let (t, merge) = merged_repo();
    for (i, v) in ["v1", "v2", "v3", "v4"].iter().enumerate() {
        let day = format!("2026-05-0{}T12:00:00+0000", i + 3);
        at(t.path(), &day, &["tag", "-a", "-m", v, v, &merge]);
    }
    let h = history(t.path(), &linked("owner/repo", 5));
    assert!(
        h.line
            .contains("first in tag v1 (4 tags hold it: v1, v2, v3 …)"),
        "{h:?}"
    );
}

#[test]
fn a_scope_changed_after_the_merge_is_said_so() {
    let (t, _) = merged_repo();
    commit(
        t.path(),
        "src/a.rs",
        "changed\n",
        "2026-05-05T12:00:00+0000",
    );
    let h = history(t.path(), &linked("owner/repo", 5));
    assert!(h.line.ends_with("; scope changed since the merge"), "{h:?}");
}

#[test]
fn a_pull_request_of_this_repository_with_no_merge_on_the_trunk_is_known_unmerged() {
    let (t, _) = merged_repo();
    let h = history(t.path(), &linked("owner/repo", 6));
    assert!(h.known, "{h:?}");
    assert!(
        h.line
            .starts_with("History: PR #6 has no merge on the trunk; "),
        "{h:?}"
    );
}

#[test]
fn up_to_three_tags_are_all_named_and_a_fourth_is_counted() {
    assert_eq!(super::line::tagged(" \n"), "in no tag");
    assert_eq!(
        super::line::tagged("v1\nv2\nv3\n"),
        "first in tag v1 (held by v1, v2, v3)"
    );
    assert_eq!(
        super::line::tagged("v1\nv2\nv3\nv4"),
        "first in tag v1 (4 tags hold it: v1, v2, v3 …)"
    );
}
