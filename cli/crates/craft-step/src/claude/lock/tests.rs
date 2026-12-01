//! The run's lock: one holder at a time, released on drop, a dead holder's taken over, a live one
//! waited for only so long, and nothing held where there is no run.

use std::time::{Duration, SystemTime};

use super::{STALE, file, hold, hold_within};

#[test]
fn one_holder_at_a_time_and_the_lock_goes_with_it() {
    let d = tempfile::tempdir().unwrap();
    let held = hold(d.path()).unwrap();
    assert!(file(d.path()).exists());
    // A second waits, then refuses.
    hold_within(d.path(), Duration::from_millis(30)).unwrap_err();
    drop(held);
    assert!(!file(d.path()).exists());
    drop(hold(d.path()).unwrap());
}

#[test]
fn a_dead_holders_lock_is_taken_over() {
    let d = tempfile::tempdir().unwrap();
    let lock = std::fs::File::create(file(d.path())).unwrap();
    lock.set_modified(SystemTime::now() - STALE - Duration::from_secs(1))
        .unwrap();
    drop(lock);
    let held = hold_within(d.path(), Duration::from_millis(30));
    assert!(held.is_ok(), "{held:?}");
}

#[test]
fn a_lock_just_under_stale_age_is_still_waited_for() {
    let d = tempfile::tempdir().unwrap();
    let lock = std::fs::File::create(file(d.path())).unwrap();
    lock.set_modified(SystemTime::now() - STALE + Duration::from_secs(5))
        .unwrap();
    drop(lock);
    hold_within(d.path(), Duration::from_millis(30)).unwrap_err();
}

#[test]
fn where_there_is_no_run_nothing_is_held() {
    let d = tempfile::tempdir().unwrap();
    let none = d.path().join("no-run");
    drop(hold(&none).unwrap());
    assert!(!none.exists(), "no directory made");
}

#[cfg(unix)]
#[test]
fn a_lock_that_cannot_be_made_is_refused_at_once_saying_why() {
    use std::os::unix::fs::PermissionsExt;
    let d = tempfile::tempdir().unwrap();
    let run = d.path().join("run");
    std::fs::create_dir(&run).unwrap();
    std::fs::set_permissions(&run, std::fs::Permissions::from_mode(0o555)).unwrap();
    let refused = hold_within(&run, Duration::from_millis(30)).unwrap_err();
    std::fs::set_permissions(&run, std::fs::Permissions::from_mode(0o755)).unwrap();
    let crate::handoff::HandoffError::Unwritable { source, .. } = refused else {
        panic!("{refused:?}");
    };
    assert_eq!(
        source.kind(),
        std::io::ErrorKind::PermissionDenied,
        "not a wait for a holder: {source}"
    );
}
