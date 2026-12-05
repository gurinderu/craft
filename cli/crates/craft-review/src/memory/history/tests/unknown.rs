use super::{MERGED, history, linked, merged_repo};
use crate::memory::PriorDecision;
use crate::memory::anchor::tests::repo::at;
use crate::memory::history::History;

#[test]
fn a_pull_request_of_another_repository_is_not_found_and_shows_nothing() {
    let (t, _) = merged_repo();
    let h = history(t.path(), &linked("other/repo", 5));
    assert!(!h.known, "{h:?}");
    assert!(
        h.line
            .contains("unknown — no pull request it links is of this repository"),
        "{h:?}"
    );
}

#[test]
fn a_record_without_links_shows_nothing() {
    let (t, _) = merged_repo();
    let d = PriorDecision {
        pulls: Vec::new(),
        ..linked("owner/repo", 5)
    };
    let h = history(t.path(), &d);
    assert_eq!(
        h,
        History::unknown("the record has no `Links:` to a pull request")
    );
}

#[test]
fn a_shallow_clone_shows_nothing() {
    let (t, _) = merged_repo();
    let c = tempfile::tempdir().unwrap();
    let from = format!("file://{}", t.path().display());
    let into = c.path().join("c");
    let into_s = into.display().to_string();
    at(
        c.path(),
        MERGED,
        &["clone", "-q", "--depth", "1", &from, &into_s],
    );
    let h = history(&into, &linked("owner/repo", 5));
    assert!(!h.known, "{h:?}");
    assert!(h.line.contains("shallow clone"), "{h:?}");
}

#[test]
fn no_trunk_shows_nothing() {
    let (t, _) = merged_repo();
    at(
        t.path(),
        MERGED,
        &["symbolic-ref", "--delete", "refs/remotes/origin/HEAD"],
    );
    at(
        t.path(),
        MERGED,
        &["update-ref", "-d", "refs/remotes/origin/main"],
    );
    let h = history(t.path(), &linked("owner/repo", 5));
    assert!(h.line.contains("no trunk resolves"), "{h:?}");
}
