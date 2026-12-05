//! The copies' directory: named for their maker, removed by the next worker once that maker is
//! gone, and by their own worker as it unwinds (realm @nick/craft, node #653).
#![cfg(unix)]

use super::{Scratch, path, sweep};

/// The identity of a process that ran and is gone, and its id.
fn gone_maker() -> (u32, String) {
    let mut child = std::process::Command::new("sleep")
        .arg("30")
        .spawn()
        .unwrap();
    let pid = child.id();
    let who = craft_store::process_identity::query(pid).unwrap().unwrap();
    child.kill().unwrap();
    child.wait().unwrap();
    (pid, who)
}

#[test]
fn a_copy_whose_maker_is_gone_is_swept_and_a_live_or_unknown_one_is_kept() {
    let root = tempfile::tempdir().unwrap();
    let r = root.path();
    let (pid, who) = gone_maker();
    let dead = r.join(format!("craft-mutants-{pid}-{who}-0"));
    let live = path(r);
    // This process's id with an identity it does not have: an earlier process's.
    let own = craft_store::process_identity::query(std::process::id())
        .unwrap()
        .unwrap();
    let (boot, _) = own.rsplit_once('_').unwrap();
    let earlier = format!("{boot}_ffffffffffffffff");
    let reused = r.join(format!("craft-mutants-{}-{earlier}-0", std::process::id()));
    let unknown = r.join(format!("craft-mutants-{pid}-unknown-0"));
    let other = r.join("someone-else");
    for d in [&dead, &live, &reused, &unknown, &other] {
        std::fs::create_dir_all(d.join("cli/target")).unwrap();
    }
    sweep(r);
    assert!(!dead.exists(), "its maker is gone");
    assert!(!reused.exists(), "another process took its maker's id");
    assert!(live.exists(), "its maker is this process");
    assert!(unknown.exists(), "no one can tell its maker is gone");
    assert!(other.exists(), "not a copy");
}

#[test]
fn a_copy_is_named_for_this_process_and_each_name_is_new() {
    let root = tempfile::tempdir().unwrap();
    let (a, b) = (path(root.path()), path(root.path()));
    assert_ne!(a, b);
    let name = a.file_name().unwrap().to_str().unwrap().to_owned();
    let who = craft_store::process_identity::query(std::process::id())
        .unwrap()
        .unwrap();
    assert!(
        name.starts_with(&format!("craft-mutants-{}-{who}-", std::process::id())),
        "{name}"
    );
}

#[test]
fn the_copy_is_removed_even_when_the_worker_panics() {
    let out = tempfile::tempdir().unwrap();
    let to = out.path().join("tree");
    std::fs::create_dir_all(to.join("a")).unwrap();
    let held = to.clone();
    let caught = std::panic::catch_unwind(move || {
        let _scratch = Scratch(held);
        panic!("the worker broke");
    });
    assert!(caught.is_err());
    assert!(!to.exists());
}
