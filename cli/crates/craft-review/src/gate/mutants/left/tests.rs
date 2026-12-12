//! Every copy a worker leaves is named: by the join, by the abandoning of a run unjoined, and when
//! its removal fails; a note the worker cannot write ends its run before any copy is made (realm
//! @nick/craft, node #653).
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::super::super::tests::exe;
use super::super::outside_tests::{left, repo, request, run, sleeper, standin};
use super::super::worker::{self, COPY, Came};
use super::super::{Mutants, abandon, join};

fn launched(dir: &Path, top: &Path) -> Mutants {
    Mutants {
        exact: false,
        dir: dir.display().to_string(),
        top: top.display().to_string(),
        workspace: "ws".into(),
        base: "main".into(),
        joined: false,
        short: String::new(),
        ..Mutants::default()
    }
}

/// A run directory whose worker recorded a copy, made it under `scratch` with no identity in its
/// name, and was killed: no result, the copy standing.
fn killed_after_its_copy(run: &Path) -> (PathBuf, PathBuf) {
    let (dir, scratch) = (run.join("mutants"), run.join("scratch"));
    std::fs::create_dir_all(&dir).unwrap();
    let copy = scratch.join("craft-mutants-1-unknown-unknown-0");
    std::fs::create_dir_all(copy.join("tree/target")).unwrap();
    std::fs::write(dir.join(COPY), copy.display().to_string()).unwrap();
    (dir, copy)
}

#[test]
fn a_killed_worker_s_copy_is_named_by_the_join() {
    let (top, run) = (repo(), crate::gate::tests::private_tmp::tempdir().unwrap());
    let (dir, copy) = killed_after_its_copy(run.path());
    let (_, line) = join(&mut launched(&dir, top.path()), Duration::ZERO);
    let line = line.unwrap();
    assert!(
        line.contains(&copy.display().to_string()) && line.contains("by hand"),
        "{line}"
    );
    assert!(
        !line.contains("could not be removed"),
        "its worker recorded no failure: {line}"
    );
}

/// A run directory whose worker answered and recorded a copy that still stands.
fn answered_with_its_copy(run: &Path) -> (PathBuf, PathBuf) {
    let (dir, copy) = killed_after_its_copy(run);
    std::fs::write(dir.join(worker::RESULT), r#"{"ran":"stopped"}"#).unwrap();
    (dir, copy)
}

#[test]
fn a_worker_that_answered_is_given_the_wait_to_remove_its_copy() {
    let run = crate::gate::tests::private_tmp::tempdir().unwrap();
    let (dir, copy) = answered_with_its_copy(run.path());
    let remover = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(400));
        std::fs::remove_dir_all(copy).unwrap();
    });
    let notes = super::said(&dir, Duration::from_secs(10));
    remover.join().unwrap();
    assert!(notes.is_empty(), "removed within the wait: {notes:?}");
}

#[test]
fn a_worker_that_never_answered_is_not_waited_for() {
    let run = crate::gate::tests::private_tmp::tempdir().unwrap();
    let (dir, copy) = killed_after_its_copy(run.path());
    let start = std::time::Instant::now();
    let notes = super::said(&dir, Duration::from_secs(10));
    assert!(
        start.elapsed() < Duration::from_secs(5),
        "waited for no one"
    );
    assert!(
        notes
            .iter()
            .any(|n| n.contains(&copy.display().to_string())),
        "{notes:?}"
    );
}

#[test]
fn a_killed_worker_s_copy_is_named_when_the_run_is_abandoned() {
    let (top, run) = (repo(), crate::gate::tests::private_tmp::tempdir().unwrap());
    let (dir, copy) = killed_after_its_copy(run.path());
    let notes = abandon(&mut launched(&dir, top.path()));
    assert!(
        notes.iter().any(
            |n| n.contains(&copy.display().to_string()) && n.contains("abandoned with the run")
        ),
        "{notes:?}"
    );
}

#[test]
fn a_copy_its_worker_could_not_record_is_never_made() {
    let (top, dir, bin) = (
        repo(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
    );
    let req = request(top.path(), dir.path(), &sleeper(bin.path()), 30);
    let mutants = dir.path().join("mutants");
    std::fs::create_dir_all(mutants.join(COPY)).unwrap();
    let (came, copy) = worker::run(&mutants, &req, std::time::Instant::now());
    let Came::Broken { message } = came else {
        panic!("{came:?}");
    };
    assert!(message.contains("recorded"), "{message}");
    assert!(copy.is_none());
    assert_eq!(left(dir.path()), 0, "no copy stands that no note names");
}

#[test]
fn a_note_of_the_copies_left_that_cannot_be_written_ends_the_run() {
    let (top, dir, bin) = (
        repo(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
    );
    let req = request(top.path(), dir.path(), &sleeper(bin.path()), 30);
    let scratch = dir.path().join("scratch");
    std::fs::create_dir_all(scratch.join("craft-mutants-1-unknown-unknown-0")).unwrap();
    std::fs::set_permissions(&scratch, std::fs::Permissions::from_mode(0o700)).unwrap();
    let mutants = dir.path().join("mutants");
    std::fs::create_dir_all(mutants.join(worker::NOTES)).unwrap();
    let (came, _) = worker::run(&mutants, &req, std::time::Instant::now());
    let Came::Broken { message } = came else {
        panic!("{came:?}");
    };
    assert!(message.contains("copies left"), "{message}");
    assert_eq!(left(dir.path()), 1, "only the copy that was there");
}

#[test]
fn the_copies_a_sweep_left_are_named_by_the_join() {
    let (top, dir, bin) = (
        repo(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
    );
    let scratch = dir.path().join("scratch");
    let other = scratch.join("craft-mutants-1-unknown-unknown-0");
    std::fs::create_dir_all(&other).unwrap();
    std::fs::set_permissions(&scratch, std::fs::Permissions::from_mode(0o700)).unwrap();
    let (_, _, line) = run(top.path(), dir.path(), &standin(bin.path()));
    assert!(
        line.contains("1 copies of a checkout") && line.contains(&other.display().to_string()),
        "{line}"
    );
    assert!(other.exists(), "left as it stands");
}

/// A stand-in cargo-mutants that leaves a directory no one may write in the copy, as a test of
/// the reviewed code may.
fn locking(bin: &Path) -> String {
    let path = bin.join("cargo");
    exe::write_executable(
        &path,
        "#!/bin/sh\n[ \"$2\" = --version ] && { echo 'cargo-mutants 27.1.0'; exit 0; }\nwhile [ $# -gt 0 ]; do case \"$1\" in -o) out=$2; shift;; -d) d=$2; shift;; esac; shift; done\nmkdir -p \"$d/locked\" && touch \"$d/locked/f\" && chmod 500 \"$d/locked\"\nmkdir -p \"$out/mutants.out\"\necho '{\"outcomes\":[{\"scenario\":\"Baseline\",\"summary\":\"Success\"}],\"total_mutants\":0,\"end_time\":\"t\"}' > \"$out/mutants.out/outcomes.json\"\nexit 0\n",
    )
    .unwrap();
    path.display().to_string()
}

/// A worker whose copy holds what it may not remove — here the walk that would open it is off, as
/// for a directory not its user's — leaves it, and the join names it with the removal's error.
#[test]
fn a_copy_its_worker_could_not_remove_is_named_with_why() {
    if nix::unistd::geteuid().is_root() {
        drop(std::io::Write::write_all(
            &mut std::io::stderr(),
            b"skipped: root removes what no one may write\n",
        ));
        return;
    }
    let (top, dir, bin) = (
        repo(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
    );
    super::super::scratch::remove::WALK_OFF.with(|f| f.set(true));
    let (_, _, line) = run(top.path(), dir.path(), &locking(bin.path()));
    super::super::scratch::remove::WALK_OFF.with(|f| f.set(false));
    let stuck: Vec<PathBuf> = std::fs::read_dir(dir.path().join("scratch"))
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .collect();
    for s in &stuck {
        super::super::scratch::remove::open(s);
    }
    assert_eq!(stuck.len(), 1, "{stuck:?}");
    assert!(
        line.contains("still there")
            && line.contains("could not be removed (Permission denied")
            && line.contains(&stuck[0].display().to_string()),
        "{line}"
    );
}

#[test]
fn a_worker_with_no_home_and_no_place_of_its_own_makes_no_copy() {
    let err = worker::place(None, None).unwrap_err();
    assert!(err.contains("no home"), "{err}");
    let home = Path::new("/h");
    assert_eq!(
        worker::place(None, Some(home.to_owned())).unwrap(),
        home.join(".craft/scratch/mutants")
    );
    let own = Path::new("/r/scratch");
    assert_eq!(
        worker::place(Some(own), Some(home.to_owned())).unwrap(),
        own.to_owned()
    );
}

#[test]
fn a_worker_whose_way_to_the_copies_others_may_write_makes_no_copy() {
    let (top, dir, bin) = (
        repo(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
    );
    let req = request(top.path(), dir.path(), &sleeper(bin.path()), 30);
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o757)).unwrap();
    let (came, copy) = worker::run(&dir.path().join("mutants"), &req, std::time::Instant::now());
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    let Came::Broken { message } = came else {
        panic!("{came:?}");
    };
    assert!(
        message.contains(&format!("chmod o-w {}", dir.path().display())),
        "{message}"
    );
    assert!(
        !message.contains("copies of a checkout"),
        "none to name: {message}"
    );
    assert!(copy.is_none());
    assert_eq!(left(dir.path()), 0);
}

#[test]
fn the_copies_under_a_way_that_is_refused_are_named_though_not_swept() {
    let (top, dir, bin) = (
        repo(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
    );
    let req = request(top.path(), dir.path(), &sleeper(bin.path()), 30);
    let left = dir.path().join("scratch/craft-mutants-1-unknown-unknown-0");
    std::fs::create_dir_all(&left).unwrap();
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o757)).unwrap();
    let (came, _) = worker::run(&dir.path().join("mutants"), &req, std::time::Instant::now());
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    let Came::Broken { message } = came else {
        panic!("{came:?}");
    };
    assert!(
        message.contains("1 copies of a checkout") && message.contains("not swept"),
        "{message}"
    );
    assert!(
        left.exists(),
        "nothing is removed under a way others may write"
    );
}
