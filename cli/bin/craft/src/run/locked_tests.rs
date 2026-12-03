//! A native driver's step that saves the run's state waits while another holds the run's lock —
//! a recovery run by hand on it, which marks its stop in that state — so neither save drops the
//! other's (realm @nick/craft, node #841).

use std::cell::RefCell;
use std::path::Path;
use std::time::Duration;

thread_local! {
    /// Whether another handle found the run's lock held as each locked step on this thread began
    /// and ended ([`super::protocol::locked`]).
    static SEEN: RefCell<Vec<bool>> = const { RefCell::new(Vec::new()) };
}

/// Notes whether another handle on `run`'s lock finds it held now.
pub(super) fn seen(run: &Path) {
    let held = std::fs::File::options()
        .read(true)
        .write(true)
        .open(craft_step::claude::lock::file(run))
        .is_ok_and(|lock| matches!(lock.try_lock(), Err(std::fs::TryLockError::WouldBlock)));
    SEEN.with(|s| s.borrow_mut().push(held));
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

/// A plain native `submit` on a run a recovery marked stopped is refused before the kind's step
/// takes anything, the state left as it was; a resume goes on to the kind's step.
pub(crate) fn refuses_a_marked_run(
    submit: impl Fn(&Path, &super::protocol::Said) -> anyhow::Result<serde_json::Value>,
) {
    use crate::observed::fence::Refused;
    let run = tempfile::tempdir().unwrap();
    let state = run.path().join("state.json");
    std::fs::write(
        &state,
        "{\n  \"version\": 1,\n  \"recoveredStop\": true\n}\n",
    )
    .unwrap();
    let before = std::fs::read(&state).unwrap();
    let e = submit(run.path(), &super::protocol::Said::default()).unwrap_err();
    let refused = e.downcast_ref::<Refused>();
    assert!(refused.is_some_and(|r| r.0 == run.path()), "{e:#}");
    assert_eq!(std::fs::read(&state).unwrap(), before, "nothing was taken");
    let resume = super::protocol::Said {
        resume: true,
        ..super::protocol::Said::default()
    };
    if let Err(e) = submit(run.path(), &resume) {
        assert!(
            e.downcast_ref::<Refused>().is_none(),
            "a resume goes on: {e:#}"
        );
    }
}

fn review() -> super::protocol::InProcess {
    #[derive(clap::Parser)]
    struct Started {
        #[command(flatten)]
        start: crate::steps::StartArgs,
    }
    let start = <Started as clap::Parser>::try_parse_from(["craft"]).unwrap();
    super::protocol::InProcess {
        start: start.start,
        record_root: std::path::PathBuf::new(),
    }
}

#[test]
fn a_native_review_s_saving_steps_wait_for_the_run_s_lock() {
    use super::protocol::{Protocol, Said};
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

#[test]
fn a_native_review_submit_refuses_a_run_a_recovery_marked_stopped() {
    use super::protocol::Protocol;
    let p = review();
    refuses_a_marked_run(|run, said| p.submit(run, said));
}

#[test]
fn a_lock_that_cannot_be_had_fails_the_step_and_runs_none_of_it() {
    use super::protocol::{Protocol, Said, locked};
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
