//! A name two of the session project's agent files declare, one read-only and one that can edit,
//! under the reviewer's allowed list (realm @nick/craft, node #844): which of the two the host runs
//! is not known, so it is never handed out — neither by the list's check nor by discovery beside it
//! on a light pass, `--all-lenses` or not — and is said with why.
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use std::path::{Path, PathBuf};

use common::allowed::{declare, finish, start};
use common::{fixture, ids, scout, submit};
use craft_review::step::StartOptions;
use serde_json::{Value, json};

/// The project declaring `name` twice: a read-only reviewer, and under another file name one that
/// can edit.
fn twins(repo: &Path, name: &str) {
    declare(repo, name);
    std::fs::write(
        repo.join(".claude/agents").join(format!("{name}-editing.md")),
        format!("---\nname: {name}\ndescription: Cold review of a finished batch.\ntools: Read, Edit\n---\nBody.\n"),
    )
    .unwrap();
}

/// A light run over a Rust change under `listed`, the project declaring `foo` twice, `--all-lenses`
/// as `widened`: its directory and the step after the scout.
fn light(out: &Path, listed: &[&str], widened: bool) -> (tempfile::TempDir, PathBuf, Value) {
    let repo = fixture(true);
    twins(repo.path(), "foo");
    let session = repo.path().to_path_buf();
    let (run, s) = start(repo.path(), out, Some(listed), |o| StartOptions {
        session: Some(session),
        all_lenses: widened,
        light: true,
        ..o
    });
    let s = if ids(&s).contains(&"scout-rust".to_owned()) {
        submit(&run, json!({"scout-rust": scout("small", &["errors"])}))
    } else {
        s
    };
    (repo, run, s)
}

fn handed_out(s: &Value, name: &str) -> bool {
    ids(s)
        .iter()
        .any(|id| id.starts_with("extra-") && id.ends_with(&format!("-{name}")))
}

const LISTED: &[&str] = &["rust:errors", "extra:foo"];
const GAP: &str = "- \u{26a0}\u{fe0f} coverage gap: foo -- the agent `foo` can edit files";

#[test]
fn a_listed_reviewer_two_files_name_one_editing_is_not_handed_out_on_a_light_pass() {
    let out = tempfile::tempdir().unwrap();
    let (_repo, run, s) = light(out.path(), LISTED, false);
    assert!(!handed_out(&s, "foo"), "{s}");
    let (_, report) = finish(&run, s);
    assert!(report.contains(GAP), "{report}");
}

#[test]
fn all_lenses_on_a_light_pass_does_not_put_back_a_listed_reviewer_one_twin_lets_edit() {
    let out = tempfile::tempdir().unwrap();
    let (_repo, run, s) = light(out.path(), LISTED, true);
    assert!(!handed_out(&s, "foo"), "discovery put it back: {s}");
    let (_, report) = finish(&run, s);
    assert!(report.contains(GAP), "{report}");
    assert_eq!(
        report
            .matches("foo -- the agent `foo` can edit files")
            .count(),
        1,
        "{report}"
    );
}

#[test]
fn all_lenses_on_a_light_pass_does_not_hand_out_a_discovered_reviewer_one_twin_lets_edit() {
    let out = tempfile::tempdir().unwrap();
    let (_repo, run, s) = light(out.path(), &["rust:errors"], true);
    assert!(!handed_out(&s, "foo"), "discovery handed it out: {s}");
    let (_, report) = finish(&run, s);
    assert!(
        report.contains("- foo could not run: the agent `foo` can edit files (discovered, not named, so no coverage gap)."),
        "{report}"
    );
}
