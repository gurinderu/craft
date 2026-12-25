//! Where the graph's program is found, stopping on a key's lock, and how long an answer is kept.

use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use super::key::{Key, digest, exe_name, file, located, there};
use super::lock::locked;
use super::{answered_within, keep, prune};
use crate::cancel::{Cancel, STOPPED};
use crate::consumers::answer::Answer;

fn sample_key() -> Key {
    serde_json::from_value(serde_json::json!({
        "craft": "0.0.0", "tool": "cbm", "walk": "walk", "top": "/repo",
        "head": "abc", "since": "merge-base 000", "worktree": "",
        "files": ["src/lib.rs"], "metrics": false, "symbols": [],
    }))
    .unwrap()
}

fn aged(path: PathBuf, hours: u64) -> PathBuf {
    let f = std::fs::File::create(&path).unwrap();
    f.set_modified(SystemTime::now() - Duration::from_hours(hours))
        .unwrap();
    path
}

#[test]
fn a_bare_name_is_found_on_the_path_and_a_path_is_taken_as_it_is() {
    let t = tempfile::tempdir().unwrap();
    let suffix = std::env::consts::EXE_SUFFIX;
    let named = format!("cbm{suffix}");
    let want = Some(t.path().join(&named));
    std::fs::write(t.path().join(&named), "").unwrap();
    std::fs::write(t.path().join("tool.exe"), "").unwrap();
    let path = Some(t.path().as_os_str().to_owned());
    assert_eq!(located("cbm", path.clone(), suffix), want);
    assert_eq!(located(&named, path.clone(), suffix), want);
    let exe = Some(t.path().join("tool.exe"));
    assert_eq!(located("tool", path.clone(), ".exe"), exe);
    assert_eq!(located("tool.exe", path, ".exe"), exe);
    assert_eq!(located("cbm", Some("".into()), suffix), None);
    let at = t.path().join("elsewhere").join("cbm");
    assert_eq!(located(&at.display().to_string(), None, suffix), Some(at));
    assert_eq!(exe_name("cbm", ""), "cbm");
    assert_eq!(exe_name("cbm", ".exe"), "cbm.exe");
    assert_eq!(exe_name("cbm.exe", ".exe"), "cbm.exe");
    assert_eq!(exe_name("cbm.EXE", ".exe"), "cbm.EXE");
    assert_eq!(exe_name("x", ".exe"), "x.exe");
}

/// Of the process's own `PATH`, which holds the git every test runs.
#[test]
fn a_graph_named_without_a_path_is_there_when_the_path_holds_it() {
    assert!(there("git"));
    assert!(!there("no-program-of-this-name"));
}

#[test]
fn a_keep_removes_the_answers_kept_longer_than_thirty_days_and_no_younger_one() {
    let t = tempfile::tempdir().unwrap();
    let old = aged(t.path().join("old.json"), 30 * 24 + 1);
    let young = aged(t.path().join("young.json"), 30 * 24 - 1);
    prune(t.path());
    assert!(!old.exists() && young.exists());
}

#[test]
fn a_pre_stopped_run_never_creates_locks_or_asks_the_graph() {
    let t = tempfile::tempdir().unwrap();
    let k = sample_key();
    let cancel = Cancel::default();
    cancel.cancel();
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
    assert!(!asked, "a stopped run called ask()");
    assert_eq!(answer.skipped, STOPPED);
    assert!(!answer.indexed && word.is_empty());
    assert!(!t.path().join("locks").exists(), "locks dir was created");
}

#[test]
fn a_stopped_run_waiting_on_a_held_key_lock_never_asks_the_graph() {
    let t = tempfile::tempdir().unwrap();
    let k = sample_key();
    let locks = t.path().join("locks");
    let held = locked(
        &locks,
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
    let start = Instant::now();
    let (answer, word) = answered_within(
        Some((&k, t.path())),
        (
            || {
                asked = true;
                (Answer::default(), true)
            },
            Duration::from_secs(3),
        ),
        &cancel,
    );
    let elapsed = start.elapsed();
    thread.join().unwrap();
    drop(held);
    assert!(!asked, "a stopped run waiting on a key lock called ask()");
    assert_eq!(answer.skipped, STOPPED);
    assert!(!answer.indexed && word.is_empty());
    assert!(
        elapsed < Duration::from_secs(2),
        "waited through stop ({elapsed:?})"
    );
}

#[test]
fn a_keep_invokes_prune_and_leaves_the_locks_directory_untouched() {
    let t = tempfile::tempdir().unwrap();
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
