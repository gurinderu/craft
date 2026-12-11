//! A changed file no lens read (realm @nick/craft, node #934): named as not reviewed and holding an
//! Approve at Warning, whatever it holds; a change every lens read reads as before; and changed
//! prose goes to the general profile's lenses that check its claims against the code.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use common::allowed::start;
use common::{finish, fixture, git, ids, prompt_of, scout, small_run, submit};
use craft_review::step;
use serde_json::{Value, json};

/// The fixture's change with `extra` beside it, each file and its text.
fn with(extra: &[(&str, &str)]) -> tempfile::TempDir {
    let repo = fixture(true);
    for (name, text) in extra {
        let at = repo.path().join(name);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, text).unwrap();
    }
    git(repo.path(), &["add", "."]);
    git(repo.path(), &["commit", "-qm", "add the rest"]);
    repo
}

fn report(done: &Value) -> String {
    std::fs::read_to_string(done["report"].as_str().unwrap()).unwrap()
}

#[test]
fn a_changed_file_no_profile_takes_is_named_and_holds_an_approve_at_warning() {
    let repo = with(&[("docs/guide.rst", "Run `f --fast`.\n")]);
    let out = tempfile::tempdir().unwrap();
    let (run, s) = small_run(repo.path(), out.path());
    let done = finish(&run, s);
    let report = report(&done);
    assert_eq!(done["verdict"], json!("Warning"), "{report}");
    let capped = done["capped"].to_string();
    assert!(
        capped.contains("changed files no profile took — NOT reviewed by any lens: docs/guide.rst"),
        "{capped}"
    );
    assert!(
        done["line"]
            .as_str()
            .unwrap()
            .contains("a coverage gap holds it at Warning, never Approve"),
        "{}",
        done["line"]
    );
    assert!(
        report.contains("## Not reviewed (no lens read them)\n\n- docs/guide.rst\n"),
        "{report}"
    );
}

#[test]
fn markdown_only_the_rust_lenses_ran_beside_is_named_and_holds_an_approve_at_warning() {
    let (repo, out) = (
        with(&[("README.md", "Run `f`.\n")]),
        tempfile::tempdir().unwrap(),
    );
    let rust = [
        "rust:errors",
        "rust:correctness",
        "rust:intent",
        "rust:tests",
    ];
    let (run, s) = start(repo.path(), out.path(), Some(&rust), |o| o);
    let done = finish(&run, s);
    let report = report(&done);
    assert_eq!(done["verdict"], json!("Warning"), "{report}");
    assert!(
        report.contains("## Not reviewed (no lens read them)\n\n- README.md\n"),
        "{report}"
    );
}

#[test]
fn a_change_every_lens_read_reads_as_before() {
    let (repo, out) = (fixture(true), tempfile::tempdir().unwrap());
    let (run, s) = small_run(repo.path(), out.path());
    let done = finish(&run, s);
    let report = report(&done);
    assert_eq!(
        (&done["verdict"], &done["line"]),
        (&json!("Approve"), &json!("Approve"))
    );
    assert_eq!(done["capped"], json!([]));
    assert!(!report.contains("## Not reviewed"), "{report}");
}

#[test]
fn changed_markdown_reaches_the_general_intent_lens_told_to_check_its_claims() {
    let repo = with(&[("README.md", "Install with `cargo install f`.\n")]);
    let out = tempfile::tempdir().unwrap();
    let run = out.path().join("run");
    let s = step::start(&common::opts(repo.path(), out.path())).unwrap();
    assert_eq!(ids(&s), ["scout-rust", "scout-general"]);
    let s = submit(
        &run,
        json!({"scout-rust": scout("small", &["errors"]), "scout-general": scout("small", &[])}),
    );
    let tasks = s["tasks"].as_array().unwrap();
    let told: Vec<&str> = tasks
        .iter()
        .filter(|t| prompt_of(t).contains("PROSE FILES: `README.md`"))
        .map(|t| t["id"].as_str().unwrap())
        .collect();
    assert!(
        told.contains(&"lens-rust-intent-r1"),
        "the intent check over both parts: {told:?}"
    );
    assert!(
        told.iter()
            .all(|id| *id == "lens-rust-intent-r1" || id.starts_with("lens-general-")),
        "no Rust-only lens is told of prose: {told:?}"
    );
    assert!(
        !ids(&s)
            .iter()
            .any(|id| id.starts_with("lens-general-correctness")),
        "a per-file lens reads no prose: {:?}",
        ids(&s)
    );
    let done = finish(&run, s);
    let report = report(&done);
    assert_eq!(done["verdict"], json!("Approve"), "{report}");
    assert!(!report.contains("## Not reviewed"), "{report}");
    assert!(
        report.contains("Held back, the part is prose and data only (read by the whole-diff lenses and security) (general): correctness"),
        "{report}"
    );
}

#[test]
fn prose_in_a_part_whose_plan_kept_only_per_file_lenses_is_named_and_holds_an_approve_at_warning() {
    let repo = with(&[
        ("x.py", "def f():\n    return 1\n"),
        ("README.md", "Run `f`.\n"),
    ]);
    let out = tempfile::tempdir().unwrap();
    let listed = [
        "rust:errors",
        "rust:correctness",
        "rust:intent",
        "rust:tests",
        "general:correctness",
    ];
    let (run, s) = start(repo.path(), out.path(), Some(&listed), |o| o);
    let done = finish(&run, s);
    let report = report(&done);
    assert_eq!(done["verdict"], json!("Warning"), "{report}");
    assert!(
        done["capped"].to_string().contains(
            "general part's files no lens of its plan reads — NOT reviewed by any lens: README.md (a coverage gap"
        ),
        "{}",
        done["capped"]
    );
    assert!(
        report.contains("## Not reviewed (no lens read them)\n\n- README.md\n\n"),
        "the code a per-file lens read is not listed: {report}"
    );
}
