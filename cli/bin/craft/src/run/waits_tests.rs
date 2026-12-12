use std::cell::RefCell;
use std::path::Path;
use std::time::{Duration, Instant};

use super::{Watch, watched};

/// A run whose join waits on its mutants, as the join says it: the line in `mutants/waiting`.
fn waiting_run() -> tempfile::TempDir {
    let run = tempfile::tempdir().unwrap();
    std::fs::create_dir(run.path().join("mutants")).unwrap();
    std::fs::write(
        run.path().join("mutants/waiting"),
        "waiting on the change's mutants: up to 412s more",
    )
    .unwrap();
    run
}

/// A submit that returns once the worker was asked to stop, or after `bound`.
fn until_stopped(run: &Path, bound: Duration) -> bool {
    let until = Instant::now() + bound;
    while Instant::now() < until {
        if run.join("mutants/stop").exists() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

#[test]
fn a_signal_while_the_join_waits_asks_the_worker_to_stop_and_the_wait_is_said_once() {
    let run = waiting_run();
    let (stopping, stop) = tokio::sync::watch::channel(None);
    stopping.send(Some(130)).unwrap();
    let said = RefCell::new(Vec::new());
    let watch = Watch {
        stop: &stop,
        said: &|l| said.borrow_mut().push(l.to_owned()),
    };
    let start = Instant::now();
    let stopped = watched(run.path(), &watch, || {
        until_stopped(run.path(), Duration::from_secs(10))
    });
    assert!(stopped, "the worker was not asked to stop");
    assert!(start.elapsed() < Duration::from_secs(5));
    assert_eq!(
        std::fs::read_to_string(run.path().join("mutants/stop")).unwrap(),
        "stopped with the run by a signal (exit 130)"
    );
    assert_eq!(
        said.into_inner(),
        vec!["waiting on the change's mutants: up to 412s more".to_owned()]
    );
}

#[test]
fn no_signal_asks_nothing_and_a_step_that_waits_on_nothing_says_nothing() {
    let run = waiting_run();
    let (_stopping, stop) = tokio::sync::watch::channel(None);
    let said = RefCell::new(Vec::new());
    let watch = Watch {
        stop: &stop,
        said: &|l| said.borrow_mut().push(l.to_owned()),
    };
    let stopped = watched(run.path(), &watch, || {
        until_stopped(run.path(), Duration::from_millis(400))
    });
    assert!(!stopped);
    assert_eq!(said.borrow().len(), 1);
    let (stopping, stop) = tokio::sync::watch::channel(None);
    stopping.send(Some(130)).unwrap();
    let idle = tempfile::tempdir().unwrap();
    let watch = Watch {
        stop: &stop,
        said: &|l| said.borrow_mut().push(l.to_owned()),
    };
    assert_eq!(watched(idle.path(), &watch, || 7), 7);
    assert_eq!(said.borrow().len(), 1, "nothing waited: nothing said");
    assert!(!idle.path().join("mutants/stop").exists());
}
