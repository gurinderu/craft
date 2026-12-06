//! The lenses craft added since the reviewer's allowed list was written (realm @nick/craft, node
//! #899): a review names each one of its parts' profiles that neither the roster the list was
//! written from nor the list holds, as the list's cut; and says, of a list that does not record what
//! it was written from, that it cannot name them.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use common::allowed::{notes, start, state};
use common::fixture;
use craft_review::composition::allow::current;
use craft_review::profile::Profile;
use craft_review::project::allowed::AllowedFrom;
use craft_review::step::StartOptions;

/// The notes of a run over the Rust fixture under `listed`, written from `from`.
fn said(listed: &[&str], from: Option<AllowedFrom>, unread: &str, all: bool) -> String {
    let (repo, out) = (fixture(true), tempfile::tempdir().unwrap());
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
        s.contains("the reviewer's allowed list does not say what it was written from (written by hand, by a craft that did not record it, or rewritten or removed by one since): a lens craft added since is cut without being named — `craft init --write --allow-current`"),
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
