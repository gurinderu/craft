//! The lenses craft added since the reviewer's allowed list was written (realm @nick/craft, node
//! #899): a review names each one of its parts' profiles that neither the roster the list was
//! written from nor the list holds, as the list's cut; and says, of a list that does not record what
//! it was written from, that it cannot name them. And the repository's own reviewers added since
//! (realm @nick/craft, node #916), read from its agent files with no discovery run.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use std::path::Path;

use common::allowed::{declare, notes, start, state};
use common::fixture;
use craft_review::composition::allow::current;
use craft_review::profile::Profile;
use craft_review::project::allowed::AllowedFrom;
use craft_review::step::StartOptions;

/// The notes of a run over the Rust fixture under `listed`, written from `from`.
fn said(listed: &[&str], from: Option<AllowedFrom>, unread: &str, all: bool) -> String {
    said_in(listed, from, (unread, all), |_| {})
}

/// The notes of a run over the Rust fixture `made` holds, under `listed`, written from `from`.
fn said_in(
    listed: &[&str],
    from: Option<AllowedFrom>,
    (unread, all): (&str, bool),
    made: impl FnOnce(&Path),
) -> String {
    let (repo, out) = (fixture(true), tempfile::tempdir().unwrap());
    made(repo.path());
    let (run, _) = start(repo.path(), out.path(), Some(listed), |o| StartOptions {
        allowed_from: from,
        allowed_from_unread: unread.into(),
        all_lenses: all,
        ..o
    });
    notes(&state(&run))
}

/// What a list was written from: today's roster, less `missing`.
fn written_without(missing: &[&str]) -> AllowedFrom {
    let roster = current::roster(&Profile::all().unwrap())
        .into_iter()
        .filter(|l| !missing.contains(&l.as_str()))
        .collect();
    AllowedFrom {
        craft: "0.63.0".into(),
        roster,
        reviewers: Some(Vec::new()),
    }
}

#[test]
fn a_lens_added_since_the_list_was_written_is_named_as_cut() {
    let from = written_without(&["rust:failure-windows", "rust:errors", "nix:purity"]);
    let s = said(&["rust:errors", "rust:tests"], Some(from), "", false);
    // The list names errors, and nix takes no part of this change: only failure-windows is new.
    assert!(
        s.contains("new since the reviewer's allowed list was written (craft 0.63.0): rust:failure-windows — the list cuts them; `craft init --propose` offers them"),
        "{s}"
    );
    assert!(
        !s.contains("nix:purity") && !s.contains("rust:errors —"),
        "{s}"
    );
    let widened = said(
        &["rust:tests"],
        Some(written_without(&["rust:failure-windows"])),
        "",
        true,
    );
    assert!(
        widened.contains("rust:failure-windows — the list would cut them"),
        "{widened}"
    );
}

#[test]
fn nothing_is_said_when_craft_added_nothing_since() {
    let s = said(&["rust:tests"], Some(written_without(&[])), "", false);
    assert!(
        !s.contains("new since") && !s.contains("written from"),
        "{s}"
    );
}

#[test]
fn a_list_that_does_not_say_what_it_was_written_from_is_said_to_cut_new_lenses_unnamed() {
    let s = said(&["rust:tests"], None, "", false);
    assert!(
        s.contains("the reviewer's allowed list does not say what it was written from (written by hand, by a craft that did not record it, or rewritten or removed by one since): a lens craft added since, or a reviewer the repository added since, is cut without being named — `craft init --write --allow-current`"),
        "{s}"
    );
    let s = said(
        &["rust:tests"],
        None,
        "review.toml: [allowed_from]: bad",
        false,
    );
    assert!(
        s.contains("the reviewer's profile's [allowed_from] section could not be read (review.toml: [allowed_from]: bad): a lens craft added since"),
        "{s}"
    );
}

#[test]
fn a_list_that_could_not_be_read_says_only_that() {
    let (repo, out) = (fixture(true), tempfile::tempdir().unwrap());
    let (run, _) = start(repo.path(), out.path(), None, |o| StartOptions {
        allowed_unread: "review.toml: [allowed]: bad".into(),
        ..o
    });
    let s = notes(&state(&run));
    assert!(
        s.contains("it allows nothing") && !s.contains("written from"),
        "{s}"
    );
}

/// What a list was written from, the repository then having `reviewers`.
fn written_with(reviewers: Option<&[&str]>) -> AllowedFrom {
    AllowedFrom {
        reviewers: reviewers.map(|r| r.iter().map(|a| (*a).to_owned()).collect()),
        ..written_without(&[])
    }
}

/// The fixture with the reviewers `auditor` and `critic`.
fn two_reviewers(repo: &Path) {
    declare(repo, "auditor");
    declare(repo, "critic");
}

#[test]
fn a_reviewer_added_since_the_list_was_written_is_named_as_cut() {
    let from = Some(written_with(Some(&["extra:auditor"])));
    let s = said_in(&["rust:tests"], from.clone(), ("", false), two_reviewers);
    // The auditor was there, and the list leaves it out on purpose: only the critic is new.
    assert!(
        s.contains("new since the reviewer's allowed list was written (craft 0.63.0): extra:critic — the list cuts them; `craft init --propose` offers them"),
        "{s}"
    );
    assert!(!s.contains("extra:auditor"), "{s}");
    assert!(!s.contains("Cold review"), "a name only: {s}");
    let taken = said_in(
        &["rust:tests", "extra:critic"],
        from.clone(),
        ("", false),
        two_reviewers,
    );
    assert!(!taken.contains("new since"), "{taken}");
    let widened = said_in(&["rust:tests"], from, ("", true), two_reviewers);
    assert!(
        widened.contains("extra:critic — the list would cut them"),
        "{widened}"
    );
}

#[test]
fn a_reviewer_and_a_lens_added_since_are_named_together() {
    let from = AllowedFrom {
        reviewers: Some(Vec::new()),
        ..written_without(&["rust:failure-windows"])
    };
    let s = said_in(&["rust:tests"], Some(from), ("", false), |r| {
        declare(r, "critic");
    });
    assert!(
        s.contains("(craft 0.63.0): rust:failure-windows, extra:critic — the list cuts them"),
        "{s}"
    );
}

#[test]
fn a_record_that_does_not_say_which_reviewers_it_had_names_each_off_the_list_apart() {
    let from = Some(written_with(None));
    let s = said_in(
        &["rust:tests", "extra:critic"],
        from,
        ("", false),
        two_reviewers,
    );
    assert!(
        s.contains("the reviewer's allowed list was written (craft 0.63.0) without saying which of the repository's own reviewers it had then: extra:auditor — not on it, perhaps added since — the list cuts them; `craft init --propose` offers them"),
        "{s}"
    );
    assert!(!s.contains("new since"), "{s}");
    let widened = said_in(
        &["rust:tests", "extra:critic"],
        Some(written_with(None)),
        ("", true),
        two_reviewers,
    );
    assert!(
        widened.contains("extra:auditor — not on it, perhaps added since — the list would cut them; `craft init --propose` offers them"),
        "under `--all-lenses`: {widened}"
    );
}

#[test]
fn an_agent_file_that_cannot_be_read_is_named_never_passed_over() {
    let from = Some(written_with(Some(&[])));
    let s = said_in(&["rust:tests"], from, ("", false), |r| {
        let agents = r.join(".claude").join("agents");
        std::fs::create_dir_all(&agents).unwrap();
        std::fs::write(agents.join("ghost.md"), [0xff, 0xfe]).unwrap();
    });
    assert!(
        s.contains("the repository's agent files under .claude/agents ghost.md could not be read: a reviewer among them added since the reviewer's allowed list was written is not named, and the list cuts it"),
        "{s}"
    );
    let widened = said_in(
        &["rust:tests"],
        Some(written_with(Some(&[]))),
        ("", true),
        |r| {
            let agents = r.join(".claude").join("agents");
            std::fs::create_dir_all(&agents).unwrap();
            std::fs::write(agents.join("ghost.md"), [0xff, 0xfe]).unwrap();
        },
    );
    assert!(
        widened.contains("ghost.md could not be read: a reviewer among them added since the reviewer's allowed list was written is not named, and the list would cut it"),
        "under `--all-lenses`: {widened}"
    );
}

#[test]
fn a_review_of_another_project_than_the_sessions_names_no_reviewer() {
    let (repo, out) = (fixture(true), tempfile::tempdir().unwrap());
    declare(repo.path(), "critic");
    // The session's own agents too: a read that ignored whose project it is would name this one.
    let elsewhere = tempfile::tempdir().unwrap();
    declare(elsewhere.path(), "critic");
    let (run, _) = start(repo.path(), out.path(), Some(&["rust:tests"]), |o| {
        StartOptions {
            allowed_from: Some(written_with(Some(&[]))),
            session: Some(elsewhere.path().to_path_buf()),
            ..o
        }
    });
    let s = notes(&state(&run));
    assert!(!s.contains("extra:critic"), "{s}");
}
