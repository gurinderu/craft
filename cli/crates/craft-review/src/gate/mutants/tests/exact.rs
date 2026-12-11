//! A delta read from a synthetic base (realm @nick/craft, node #923): the launch hands the worker
//! that commit as read exactly, the run's state keeps it so through a save, the worker's diff and
//! the join's lines both start at it — never at its merge-base with `HEAD`.

use std::time::Duration;

use super::super::{Launch, Mutants, join, launch};
use super::{MISSED_BIG, cargo, passed, repo, setup, worker};
use crate::gate::tests::{exe, git};

/// A commit no ancestor of `HEAD` whose tree is the branch's but for `add`: the delta from it
/// changes `add` on line 1 alone, where the change from its merge-base changes `big` on line 2.
fn synthetic(top: &std::path::Path) -> String {
    let lib = "pub fn add(a: i32) -> i32 { a * 1 }\npub fn big(x: i32) -> bool { x >= 10 }\n";
    // Off the branch point, so where it meets `HEAD` is that point, from which the change is `big`.
    git(top, &["checkout", "-q", "--detach", "HEAD~1"]);
    std::fs::write(top.join("src/lib.rs"), lib).unwrap();
    git(top, &["commit", "-qam", "the synthetic side"]);
    let s = std::process::Command::new("git")
        .arg("-C")
        .arg(top)
        .args(["rev-parse", "HEAD"])
        .output()
        .unwrap();
    git(top, &["checkout", "-q", "change"]);
    String::from_utf8(s.stdout).unwrap().trim().to_owned()
}

#[test]
fn a_synthetic_base_is_read_exactly_by_the_worker_and_the_join_through_a_saved_state() {
    let (top, run, bin) = (
        repo(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
    );
    let base = synthetic(top.path());
    std::fs::set_permissions(
        run.path(),
        std::os::unix::fs::PermissionsExt::from_mode(0o700),
    )
    .unwrap();
    let worker_exe = bin.path().join("worker");
    exe::write_executable(&worker_exe, "#!/bin/sh\nexit 0\n").unwrap();
    let s = super::MutantsSetup {
        exe: worker_exe,
        scratch: Some(run.path().join("scratch")),
        ..setup(cargo(bin.path(), MISSED_BIG, 0, 2))
    };
    let files = ["src/lib.rs".to_owned()];
    let (m, lines) = launch(&Launch {
        run_dir: run.path(),
        top: top.path(),
        since: crate::git::Since::Commit(&base),
        rust_files: &files,
        other_profiles: false,
        gate: &passed(false),
        setup: Ok(&s),
        cancel: &crate::cancel::Cancel::default(),
    });
    assert!(m.running(), "{lines:?}");
    assert!(m.exact && m.base == base, "{m:?}");
    let dir = run.path().join("mutants");
    let req: worker::Request =
        serde_json::from_str(&std::fs::read_to_string(dir.join(worker::REQUEST)).unwrap()).unwrap();
    assert!(req.exact && req.base == base, "{req:?}");
    // The run's state saved and read again between the launch and the join.
    let saved = serde_json::to_string(&m).unwrap();
    assert!(saved.contains("\"exact\":true"), "{saved}");
    let mut m: Mutants = serde_json::from_str(&saved).unwrap();
    assert!(m.exact, "{m:?}");
    worker::work(&dir).unwrap();
    let diff = std::fs::read_to_string(dir.join(worker::DIFF)).unwrap();
    assert!(
        diff.contains("+pub fn add(a: i32) -> i32 { a + 1 }") && !diff.contains("+pub fn big"),
        "the worker's diff starts at the synthetic base: {diff}"
    );
    let (found, line) = join(&mut m, Duration::ZERO);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(
        (found[0]["file"].as_str(), found[0]["line"].as_u64()),
        (Some("src/lib.rs"), Some(1)),
        "the join's lines start at the synthetic base: {found:?}"
    );
    let line = line.unwrap();
    assert!(
        line.contains("1 more survived in neighbouring functions"),
        "{line}"
    );
}
