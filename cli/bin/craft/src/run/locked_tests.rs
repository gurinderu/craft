//! A native driver's step that saves the run's state waits while another holds the run's lock —
//! a recovery run by hand on it, which marks its stop in that state — so neither save drops the
//! other's (realm @nick/craft, node #841).

use std::cell::RefCell;
use std::path::Path;
use std::time::Duration;

use super::lock::locked;
use super::protocol::{InProcess, Protocol, Said};

thread_local! {
    /// Whether another handle found the run's lock held as each locked step on this thread began
    /// and ended ([`super::lock::locked`]).
    static SEEN: RefCell<Vec<bool>> = const { RefCell::new(Vec::new()) };
}

/// Whether another handle on `run`'s lock finds it held now.
pub(crate) fn held_now(run: &Path) -> bool {
    std::fs::File::options()
        .read(true)
        .write(true)
        .open(craft_step::claude::lock::file(run))
        .is_ok_and(|lock| matches!(lock.try_lock(), Err(std::fs::TryLockError::WouldBlock)))
}

/// Notes whether another handle on `run`'s lock finds it held now.
pub(super) fn seen(run: &Path) {
    let held = held_now(run);
    SEEN.with(|s| s.borrow_mut().push(held));
}

/// What `f` gives, and what [`seen`] noted while it ran on this thread: two notes for each hold of
/// a run's lock, as it began and as it ended.
pub(crate) fn holds<T>(f: impl FnOnce() -> T) -> (T, Vec<bool>) {
    SEEN.with(RefCell::take);
    let got = f();
    (got, SEEN.with(RefCell::take))
}

/// Runs `step` on a run whose lock this test holds: it must not end before the lock is let go,
/// and the lock must stay held from the start of the locked step to its end.
pub(crate) fn waits_for_the_lock<T: Send + 'static>(
    step: impl FnOnce(&Path) -> T + Send + 'static,
) {
    let run = tempfile::tempdir().unwrap();
    let held = craft_step::claude::lock::hold(run.path()).unwrap();
    let dir = run.path().to_path_buf();
    let stepped = std::thread::spawn(move || {
        let _stepped = step(&dir);
        SEEN.with(RefCell::take)
    });
    std::thread::sleep(Duration::from_millis(400));
    assert!(
        !stepped.is_finished(),
        "the step went on while another held the run's lock"
    );
    drop(held);
    let seen = stepped
        .join()
        .expect("the step ends once the lock is let go");
    assert!(
        !seen.is_empty() && seen.iter().all(|held| *held),
        "the step ran with the run's lock let go: {seen:?}"
    );
}

fn review() -> InProcess<'static> {
    #[derive(clap::Parser)]
    struct Started {
        #[command(flatten)]
        start: crate::steps::StartArgs,
    }
    let start = <Started as clap::Parser>::try_parse_from(["craft"]).unwrap();
    InProcess {
        start: start.start,
        record_root: std::path::PathBuf::new(),
        told: None,
    }
}

#[test]
fn a_native_review_s_saving_steps_wait_for_the_run_s_lock() {
    let p = review();
    waits_for_the_lock(move |run| p.submit(run, &Said::default()).is_ok());
    let p = review();
    waits_for_the_lock(move |run| p.comment(run).is_ok());
    let p = review();
    waits_for_the_lock(move |run| p.unfinished(run, &[]).is_some());
}

#[test]
fn the_claude_code_driver_s_comment_waits_for_the_run_s_lock() {
    waits_for_the_lock(|run| {
        crate::comment::comment(&crate::comment::CommentArgs {
            run: run.to_path_buf(),
            pr: None,
            record_root: None,
            paging: crate::paged::Paging::default(),
        })
        .is_ok()
    });
}

/// The review's resume half holds only that the mark refuses no resume: a review laid out with no
/// repository cannot move on, so the save that clears the mark is held by `craft-review`'s
/// `the_save_that_commits_a_step_clears_the_mark`, not here.
#[test]
fn a_native_review_submit_refuses_a_run_a_recovery_marked_stopped() {
    let p = review();
    super::marked_tests::refuses_a_marked_run(
        super::marked_tests::review,
        |run, said| p.submit(run, said).map_err(|f| f.error),
        false,
    );
}

#[test]
fn a_lock_that_cannot_be_had_fails_the_step_and_runs_none_of_it() {
    let run = tempfile::tempdir().unwrap();
    // A lock file that cannot be opened for writing: no lock is had.
    std::fs::create_dir(craft_step::claude::lock::file(run.path())).unwrap();
    let e = locked(run.path(), || -> anyhow::Result<()> {
        panic!("no step runs without the lock")
    })
    .unwrap_err();
    assert!(
        format!("{e:#}").contains("taking the run's lock in"),
        "{e:#}"
    );
    let lost = review().unfinished(run.path(), &[]).unwrap();
    assert_eq!(lost.len(), 1, "{lost:?}");
    assert!(
        lost[0].starts_with("the run record — taking the run's lock in"),
        "{lost:?}"
    );
    let said = review().submit(run.path(), &Said::default()).unwrap_err();
    assert!(
        format!("{said:#}").contains("taking the run's lock in"),
        "{said:#}"
    );
}

#[test]
fn a_native_review_files_a_refused_run_s_stop_as_a_review() {
    let p = review();
    super::marked_tests::refiles_as_its_kind(
        super::marked_tests::review,
        |run, said| p.submit(run, said).map_err(|f| f.error),
        "the run files no record",
    );
}
