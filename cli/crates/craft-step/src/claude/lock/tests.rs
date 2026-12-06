//! The run's lock: one holder at a time, a live one never taken over however old its file, the
//! lock freed when its holder drops it or dies and never by another, its file never deleted, a
//! wait that ends at its bound saying why, and nothing held where there is no run.

use std::io::ErrorKind;
use std::path::Path;
use std::time::{Duration, Instant, SystemTime};

use super::{file, hold, hold_within};
use crate::handoff::HandoffError;

const SHORT: Duration = Duration::from_millis(50);

/// The I/O error a hold refused for another holder carries: the lock held past the wait, its own
/// variant, apart from a lock that cannot be opened.
fn why(refused: HandoffError) -> std::io::Error {
    let HandoffError::Busy { source, .. } = refused else {
        panic!("{refused:?}");
    };
    source
}

#[test]
fn two_holders_exclude_each_other_and_the_wait_ends_at_its_bound_saying_why() {
    let d = tempfile::tempdir().unwrap();
    let held = hold(d.path()).unwrap();
    let began = Instant::now();
    let refused = why(hold_within(d.path(), SHORT).unwrap_err());
    assert!(began.elapsed() >= SHORT, "it waited its bound");
    assert_eq!(refused.kind(), ErrorKind::TimedOut, "{refused}");
    assert!(
        refused.to_string().contains("another step held it"),
        "{refused}"
    );
    drop(held);
    drop(hold_within(d.path(), SHORT).unwrap());
}

#[test]
fn a_live_holder_is_never_taken_over_however_old_its_file() {
    let d = tempfile::tempdir().unwrap();
    let _held = hold(d.path()).unwrap();
    let old = SystemTime::now() - Duration::from_secs(3600);
    std::fs::File::options()
        .write(true)
        .open(file(d.path()))
        .unwrap()
        .set_modified(old)
        .unwrap();
    why(hold_within(d.path(), SHORT).unwrap_err());
}

#[test]
fn dropping_one_holder_frees_no_other_and_the_file_stays() {
    let d = tempfile::tempdir().unwrap();
    drop(hold(d.path()).unwrap());
    assert!(file(d.path()).exists(), "the lock's file is never deleted");
    let held = hold(d.path()).unwrap();
    // A waiter that gave up drops its own handle on the file: the holder keeps the lock.
    why(hold_within(d.path(), SHORT).unwrap_err());
    why(hold_within(d.path(), SHORT).unwrap_err());
    drop(held);
    drop(hold_within(d.path(), SHORT).unwrap());
}

/// The environment variable that makes [`a_child_process_holds_the_lock`] hold the lock of the
/// run it names; without it that test does nothing.
const CHILD: &str = "CRAFT_STEP_LOCK_CHILD";

#[test]
fn a_child_process_holds_the_lock() {
    let Some(dir) = std::env::var_os(CHILD) else {
        return;
    };
    let dir = Path::new(&dir);
    let _held = hold(dir).unwrap();
    std::fs::write(dir.join("held"), "").unwrap();
    std::thread::sleep(Duration::from_secs(120));
}

#[test]
fn a_holder_that_dies_frees_the_lock() {
    let d = tempfile::tempdir().unwrap();
    let mut child = Killed(
        std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "claude::lock::tests::a_child_process_holds_the_lock",
                "--test-threads=1",
            ])
            .env(CHILD, d.path())
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap(),
    );
    let began = Instant::now();
    while !d.path().join("held").exists() {
        assert!(
            began.elapsed() < Duration::from_secs(60),
            "the child never held it"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    why(hold_within(d.path(), SHORT).unwrap_err());
    child.0.kill().unwrap();
    child.0.wait().unwrap();
    drop(hold_within(d.path(), Duration::from_secs(5)).unwrap());
}

/// A child process killed however the test ends, so a failing assertion leaves none behind.
struct Killed(std::process::Child);

impl Drop for Killed {
    fn drop(&mut self) {
        let _gone = self.0.kill();
        let _reaped = self.0.wait();
    }
}

#[cfg(unix)]
#[test]
fn a_lock_that_cannot_be_made_is_refused_at_once_saying_why() {
    use std::os::unix::fs::PermissionsExt;
    let d = tempfile::tempdir().unwrap();
    let run = d.path().join("run");
    std::fs::create_dir(&run).unwrap();
    std::fs::set_permissions(&run, std::fs::Permissions::from_mode(0o555)).unwrap();
    let refused = hold_within(&run, Duration::from_secs(30));
    std::fs::set_permissions(&run, std::fs::Permissions::from_mode(0o755)).unwrap();
    // Not a wait for a holder: the lock's own failure, never said as another holding it.
    let HandoffError::Unwritable { source, .. } = refused.unwrap_err() else {
        panic!("a lock that cannot be made is no busy run");
    };
    assert_eq!(source.kind(), ErrorKind::PermissionDenied, "{source}");
}

#[test]
fn where_there_is_no_run_nothing_is_held() {
    let d = tempfile::tempdir().unwrap();
    let none = d.path().join("no-run");
    drop(hold(&none).unwrap());
    assert!(!none.exists(), "no directory made");
}
