//! A stopped review whose round link could not be left says so beside what its record did, never
//! as its record's own failure (realm @nick/craft, node #982).

use std::path::Path;
use std::process::Command;

use serde_json::json;

use super::super::{Kind, filed_by};
use super::args;

fn git(dir: &Path, args: &[&str]) {
    let ok = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.com")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.com")
        .status()
        .unwrap();
    assert!(ok.success(), "git {args:?}");
}

#[test]
fn a_link_not_left_is_said_beside_a_review_that_files_no_record() {
    let (repo, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let d = repo.path();
    git(d, &["init", "-q", "-b", "main"]);
    std::fs::write(d.join("app.py"), "x = 1\n").unwrap();
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "init"]);
    git(d, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    std::fs::write(d.join("app.py"), "x = 2\n").unwrap();
    git(d, &["commit", "-qam", "change"]);
    let run = out.path().join("run");
    craft_review::step::start(&craft_review::step::StartOptions {
        cwd: d.to_path_buf(),
        run_dir: run.clone(),
        ..craft_review::step::StartOptions::default()
    })
    .unwrap();
    std::fs::create_dir(run.join("round.json")).unwrap();
    let got = filed_by(
        Kind::Review,
        &args(Some(&run)),
        &super::store_of(out.path()),
    )
    .unwrap();
    assert_eq!(got["filed"], json!(false), "{got}");
    assert_eq!(
        got["why"],
        json!("the run files no record, or its record was filed already"),
        "{got}"
    );
    assert_eq!(
        got["lost"],
        json!([]),
        "round-link failure must not be placed in telemetry lost: {got}"
    );
    assert!(
        got["unlinked"]
            .as_str()
            .is_some_and(|s| s.starts_with("the round link of this run was not left: ")),
        "{got}"
    );
}
