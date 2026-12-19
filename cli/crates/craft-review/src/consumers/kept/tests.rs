//! Where the graph's program is found, a key's lock, and how long an answer is kept.

use std::time::{Duration, SystemTime};

use super::key::{Key, digest, exe_name, file, located};
use super::lock::locked;
use super::{answered_within, keep, prune};
use crate::cancel::{Cancel, STOPPED};
use crate::consumers::answer::Answer;

fn sample_key() -> Key {
    serde_json::from_value(serde_json::json!({
        "craft": "0.0.0",
        "tool": "cbm",
        "walk": "walk",
        "top": "/repo",
        "head": "abc",
        "since": "merge-base 000",
        "worktree": "",
        "files": ["src/lib.rs"],
        "metrics": false,
        "symbols": [],
    }))
    .unwrap()
}

#[test]
fn a_bare_name_is_found_on_the_path_and_a_path_is_taken_as_it_is() {
    let t = tempfile::tempdir().unwrap();
    let named = format!("cbm{}", std::env::consts::EXE_SUFFIX);
    std::fs::write(t.path().join(&named), "").unwrap();
    let path = Some(t.path().as_os_str().to_owned());
    assert_eq!(located("cbm", path), Some(t.path().join(&named)));
    assert_eq!(located("cbm", Some("".into())), None);
    let at = t.path().join("elsewhere").join("cbm");
    let named = at.display().to_string();
    assert_eq!(located(&named, None), Some(at));
    assert_eq!(exe_name("cbm", ""), "cbm");
    assert_eq!(exe_name("cbm", ".exe"), "cbm.exe");
    assert_eq!(exe_name("cbm.exe", ".exe"), "cbm.exe");
    assert_eq!(exe_name("cbm.EXE", ".exe"), "cbm.EXE");
    assert_eq!(exe_name("x", ".exe"), "x.exe");
}

#[test]
fn a_keep_removes_the_answers_kept_longer_than_thirty_days_and_no_younger_one() {
    let t = tempfile::tempdir().unwrap();
    let aged = |name: &str, hours: u64| {
        let p = t.path().join(name);
        let f = std::fs::File::create(&p).unwrap();
        f.set_modified(SystemTime::now() - Duration::from_hours(hours))
            .unwrap();
        p
    };
    let old = aged("old.json", 30 * 24 + 1);
    let young = aged("young.json", 30 * 24 - 1);
    prune(t.path());
    assert!(!old.exists() && young.exists());
}

#[test]
fn a_key_s_lock_is_had_by_one_run_at_a_time_and_waited_for_no_longer_than_asked() {
    let t = tempfile::tempdir().unwrap();
    let wait = Duration::from_millis(300);
    let none = Cancel::default();
    let first = locked(t.path(), "k", wait, &none).unwrap();
    let start = std::time::Instant::now();
    assert!(locked(t.path(), "k", wait, &none).is_none());
    assert!(start.elapsed() >= wait, "it did not wait");
    assert!(
        locked(t.path(), "other", wait, &none).is_some(),
        "another key's"
    );
    let stopped = Cancel::default();
    stopped.cancel();
    let start = std::time::Instant::now();
    assert!(locked(t.path(), "k", Duration::from_secs(30), &stopped).is_none());
    assert!(
        start.elapsed() < Duration::from_secs(5),
        "a stop was waited through"
    );
    drop(first);
    assert!(
        locked(t.path(), "k", wait, &none).is_some(),
        "a lock let go stays had"
    );
}

#[test]
fn a_stopped_run_waiting_on_a_held_key_lock_never_asks_the_graph() {
    let t = tempfile::tempdir().unwrap();
    let k = sample_key();
    let held = locked(
        &t.path().join("locks"),
        &digest(&k),
        Duration::from_secs(1),
        &Cancel::default(),
    )
    .unwrap();
    let cancel = Cancel::default();
    let stopper = cancel.clone();
    let thread = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(150));
        stopper.cancel();
    });
    let mut asked = false;
    let (answer, word) = answered_within(
        Some((&k, t.path())),
        (
            || {
                asked = true;
                (Answer::default(), true)
            },
            Duration::from_secs(30),
        ),
        &cancel,
    );
    thread.join().unwrap();
    drop(held);
    assert!(!asked, "a stopped run waiting on a key lock called ask()");
    assert_eq!(answer.skipped, STOPPED);
    assert!(!answer.indexed && word.is_empty());
}

#[test]
fn a_keep_invokes_prune_and_leaves_the_locks_directory_untouched() {
    let t = tempfile::tempdir().unwrap();
    let aged = |path: std::path::PathBuf, hours: u64| {
        let f = std::fs::File::create(&path).unwrap();
        f.set_modified(SystemTime::now() - Duration::from_hours(hours))
            .unwrap();
        path
    };
    let old = aged(t.path().join("old.json"), 30 * 24 + 1);
    let young = aged(t.path().join("young.json"), 30 * 24 - 1);
    let locks = t.path().join("locks");
    std::fs::create_dir_all(&locks).unwrap();
    let old_lock = aged(locks.join("stale.lock"), 30 * 24 + 1);
    let old_dir = std::process::Command::new("touch")
        .args(["-d", "2000-01-01", &locks.display().to_string()])
        .status()
        .unwrap();
    assert!(old_dir.success());

    let k = sample_key();
    keep(t.path(), &k, &Answer::default());

    assert!(file(t.path(), &k).exists(), "the kept answer was not saved");
    assert!(!old.exists(), "keep() did not prune an expired answer");
    assert!(young.exists(), "keep() pruned a young answer");
    assert!(locks.is_dir(), "keep() removed the locks directory");
    assert!(old_lock.exists(), "keep() removed a file inside locks/");
}
