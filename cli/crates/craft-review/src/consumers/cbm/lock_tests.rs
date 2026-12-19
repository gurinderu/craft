use std::time::{Duration, Instant};

use super::super::CbmError;
use super::take;
use crate::cancel::Cancel;

#[test]
fn a_stopped_taker_never_makes_an_uncontended_lock() {
    let t = tempfile::tempdir().unwrap();
    let locks = t.path().join("locks");
    let cancel = Cancel::default();
    cancel.cancel();
    let until = Instant::now() + Duration::from_secs(30);
    let why = take((&locks, Duration::from_secs(600)), "p", until, &cancel).unwrap_err();
    assert_eq!(why, CbmError::Stopped);
    assert!(!locks.exists(), "a stopped run created the locks directory");
}

#[test]
fn a_stopped_taker_waiting_on_a_held_lock_returns_stopped() {
    let t = tempfile::tempdir().unwrap();
    let locks = t.path().join("locks");
    let held = take(
        (&locks, Duration::from_secs(600)),
        "p",
        Instant::now() + Duration::from_secs(1),
        &Cancel::default(),
    )
    .unwrap();
    let cancel = Cancel::default();
    let stopper = cancel.clone();
    let thread = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(150));
        stopper.cancel();
    });
    let start = Instant::now();
    let why = take(
        (&locks, Duration::from_secs(600)),
        "p",
        Instant::now() + Duration::from_secs(3),
        &cancel,
    )
    .unwrap_err();
    let elapsed = start.elapsed();
    thread.join().unwrap();
    held.release();
    assert_eq!(why, CbmError::Stopped);
    assert!(
        elapsed < Duration::from_secs(2),
        "a stop was waited through ({elapsed:?})"
    );
}

#[test]
fn of_two_takers_of_a_dead_holder_s_lock_exactly_one_holds_it() {
    for _ in 0..40 {
        let t = tempfile::tempdir().unwrap();
        let dir = t.path().join("p.lock");
        std::fs::create_dir_all(&dir).unwrap();
        let old = std::process::Command::new("touch")
            .args(["-d", "2000-01-01", &dir.display().to_string()])
            .status()
            .unwrap();
        assert!(old.success());
        let barrier = std::sync::Barrier::new(4);
        let held = std::thread::scope(|s| {
            let takers: Vec<_> = (0..4)
                .map(|_| {
                    s.spawn(|| {
                        barrier.wait();
                        let until = Instant::now() + Duration::from_millis(300);
                        take(
                            (t.path(), Duration::from_secs(600)),
                            "p",
                            until,
                            &Cancel::default(),
                        )
                        .is_ok()
                    })
                })
                .collect();
            takers
                .into_iter()
                .map(|h| h.join().unwrap())
                .filter(|held| *held)
                .count()
        });
        assert_eq!(held, 1, "more than one holds the lock");
    }
}
