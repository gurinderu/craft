//! A key's lock: mutual exclusion, wait bound, and stopping before or while waiting.

use std::time::{Duration, Instant};

use super::locked;
use crate::cancel::Cancel;

#[test]
fn a_key_s_lock_is_had_by_one_run_at_a_time_and_waited_for_no_longer_than_asked() {
    let t = tempfile::tempdir().unwrap();
    let wait = Duration::from_millis(300);
    let none = Cancel::default();
    let first = locked(t.path(), "k", wait, &none).unwrap();
    let start = Instant::now();
    assert!(locked(t.path(), "k", wait, &none).is_none());
    assert!(start.elapsed() >= wait, "it did not wait");
    assert!(
        locked(t.path(), "other", wait, &none).is_some(),
        "another key's"
    );
    drop(first);
    assert!(
        locked(t.path(), "k", wait, &none).is_some(),
        "a lock let go stays had"
    );
}

#[test]
fn a_stopped_call_never_creates_the_locks_directory_or_lock_file() {
    let t = tempfile::tempdir().unwrap();
    let locks = t.path().join("locks");
    let stopped = Cancel::default();
    stopped.cancel();
    assert!(locked(&locks, "k", Duration::from_secs(30), &stopped).is_none());
    assert!(
        !locks.exists(),
        "a stopped call created the locks directory"
    );
    assert!(locked(t.path(), "k", Duration::from_secs(30), &stopped).is_none());
    assert!(
        !t.path().join("k.lock").exists(),
        "a stopped call created the lock file"
    );
}

#[test]
fn a_stopped_call_waiting_on_a_held_lock_returns_promptly() {
    let t = tempfile::tempdir().unwrap();
    let locks = t.path().join("locks");
    let held = locked(&locks, "k", Duration::from_secs(1), &Cancel::default()).unwrap();
    let cancel = Cancel::default();
    let stopper = cancel.clone();
    let thread = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(150));
        stopper.cancel();
    });
    let start = Instant::now();
    let got = locked(&locks, "k", Duration::from_secs(3), &cancel);
    let elapsed = start.elapsed();
    thread.join().unwrap();
    drop(held);
    assert!(got.is_none());
    assert!(
        elapsed < Duration::from_secs(2),
        "a stop was waited through ({elapsed:?})"
    );
}
