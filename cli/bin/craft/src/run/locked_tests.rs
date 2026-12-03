//! A native driver's step that saves the run's state waits while another holds the run's lock —
//! a recovery run by hand on it, which marks its stop in that state — so neither save drops the
//! other's (realm @nick/craft, node #841).

use std::path::Path;
use std::time::Duration;

/// Runs `step` on a run whose lock this test holds: it must not end before the lock is let go.
pub(super) fn waits_for_the_lock<T: Send + 'static>(
    step: impl FnOnce(&Path) -> T + Send + 'static,
) {
    let run = tempfile::tempdir().unwrap();
    let held = craft_step::claude::lock::hold(run.path()).unwrap();
    let dir = run.path().to_path_buf();
    let stepped = std::thread::spawn(move || step(&dir));
    std::thread::sleep(Duration::from_millis(400));
    assert!(
        !stepped.is_finished(),
        "the step went on while another held the run's lock"
    );
    drop(held);
    stepped
        .join()
        .expect("the step ends once the lock is let go");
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
