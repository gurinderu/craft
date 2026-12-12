//! The join waits until the worker ends or its own budget is spent, not a fixed time after the
//! lens rounds (realm @nick/craft, node #948): at most what one submit waits when the driver bounds
//! its submits, a stop the driver is given reaching the worker, a finished worker read at once.

use std::path::Path;
use std::time::{Duration, Instant};

use super::super::wait::{By, STEP, Wait, now_ms};
use super::super::worker::{self, Came};
use super::super::{Mutants, join_now, stop_waiting, waiting};
use super::{MISSED_BIG, cargo, gone, launched, repo, request, work};

/// `launched` with its budget and launch kept, as a launch now keeps them.
fn kept(top: &Path, run: &Path, budget_secs: u64, launched_ms: u64) -> Mutants {
    Mutants {
        budget_secs,
        launched_ms,
        ..launched(top, run)
    }
}

/// Starts the worker of `top` in `run` on a stand-in cargo-mutants that runs `sleep` seconds,
/// within `budget_secs`, and waits until cargo-mutants is up: its pid file.
fn running(
    top: &Path,
    run: &Path,
    bin: &Path,
    (sleep, budget_secs): (u32, u64),
) -> std::thread::JoinHandle<()> {
    let dir = request(top, run, &cargo(bin, MISSED_BIG, sleep, 2), budget_secs);
    let worker = std::thread::spawn(move || worker::work(&dir).unwrap());
    let pid = bin.join("cargo.pid");
    let deadline = Instant::now() + Duration::from_secs(10);
    while !pid.is_file() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    worker
}

#[test]
fn the_wait_is_what_is_left_of_their_budget_however_long_past_two_minutes() {
    let m = |budget_secs, launched_ms| Mutants {
        budget_secs,
        launched_ms,
        ..Mutants::default()
    };
    let at = 1_000_000_000;
    // Launched a minute before the rounds ended, on the default ten minutes: nine more, and the
    // worker's own margin to stop cargo-mutants and say so.
    let w = Wait::of(&m(600, at - 60_000), at, None);
    assert_eq!((w.at_most, w.by), (Duration::from_secs(555), By::Budget));
    assert!(w.at_most > Duration::from_mins(2));
    // The driver's bound on one submit, when shorter, bounds it; when longer, it does not.
    let w = Wait::of(&m(600, at - 60_000), at, Some(STEP));
    assert_eq!((w.at_most, w.by), (STEP, By::Step));
    let w = Wait::of(&m(600, at - 500_000), at, Some(STEP));
    assert_eq!((w.at_most, w.by), (Duration::from_secs(115), By::Budget));
    // A budget spent long ago leaves nothing to wait for.
    let w = Wait::of(&m(60, at - 600_000), at, None);
    assert_eq!((w.at_most, w.by), (Duration::ZERO, By::Budget));
    // Where the budget ends just as the submit's bound does, the budget is named.
    let w = Wait::of(&m(600, at - 315_000), at, Some(STEP));
    assert_eq!((w.at_most, w.by), (STEP, By::Budget));
    // A state an earlier release wrote kept neither, or one alone: the bound the join had then.
    for (budget, launched) in [(0, 0), (600, 0), (0, at - 60_000)] {
        let w = Wait::of(&m(budget, launched), at, None);
        assert_eq!((w.at_most, w.by), (Duration::from_mins(2), By::Legacy));
    }
}

#[test]
fn one_submit_of_the_claude_code_driver_waits_inside_its_bash_call_with_room_to_file() {
    // The submit's Bash call has 600 s: the run's lock may take 45 s first, a worker that does not
    // answer has two stop graces after the wait, and filing and posting after it take up to 210 s.
    assert!(
        Duration::from_secs(45) + STEP + Duration::from_secs(20) + Duration::from_secs(210)
            <= Duration::from_secs(600)
    );
}

#[test]
fn a_worker_still_running_within_its_budget_is_waited_for_and_its_survivors_read() {
    let (top, run, bin) = (
        repo(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
    );
    let worker = running(top.path(), run.path(), bin.path(), (3, 60));
    let mut m = kept(top.path(), run.path(), 60, now_ms());
    let start = Instant::now();
    let (found, line) = join_now(&mut m, None);
    worker.join().unwrap();
    let line = line.unwrap();
    assert!(start.elapsed() >= Duration::from_secs(1), "it did not wait");
    assert_eq!(found.len(), 1, "{line}");
    assert!(line.contains("1 survived of 2 tested"), "{line}");
    assert!(!line.contains("stopped"), "{line}");
    assert_eq!(m.degraded_note(), None, "{line}");
    assert_eq!(
        waiting(run.path()),
        None,
        "the join no longer says it waits"
    );
}

#[test]
fn a_worker_its_budget_stopped_says_the_baseline_did_not_finish_within_it() {
    let (top, run, bin) = (
        repo(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
    );
    let worker = running(top.path(), run.path(), bin.path(), (60, 5));
    let mut m = kept(top.path(), run.path(), 5, now_ms());
    let start = Instant::now();
    let (found, line) = join_now(&mut m, None);
    worker.join().unwrap();
    let line = line.unwrap();
    assert!(found.is_empty());
    assert!(start.elapsed() < Duration::from_secs(30), "{line}");
    assert!(
        line.contains("their budget ran out after")
            && line.contains("the unmutated baseline did not finish within it"),
        "{line}"
    );
    assert!(!line.contains("stopped at the join"), "{line}");
}

#[test]
fn a_worker_past_its_budget_that_did_not_stop_itself_is_stopped_with_the_budget_named() {
    let (top, run, bin) = (
        repo(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
    );
    let worker = running(top.path(), run.path(), bin.path(), (60, 120));
    // The state says a minute's budget, spent ten minutes ago: nothing is left to wait.
    let mut m = kept(top.path(), run.path(), 60, now_ms() - 600_000);
    let (_, line) = join_now(&mut m, None);
    worker.join().unwrap();
    let line = line.unwrap();
    assert!(
        line.contains("stopped at the join once their budget of 60s ran out"),
        "{line}"
    );
    assert!(gone(
        &std::fs::read_to_string(bin.path().join("cargo.pid")).unwrap()
    ));
}

#[test]
fn the_most_one_submit_waits_stops_a_worker_and_names_that_bound() {
    let (top, run, bin) = (
        repo(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
    );
    let worker = running(top.path(), run.path(), bin.path(), (60, 120));
    let mut m = kept(top.path(), run.path(), 120, now_ms());
    let (_, line) = join_now(&mut m, Some(Duration::from_millis(300)));
    worker.join().unwrap();
    let line = line.unwrap();
    assert!(
        line.contains("the most one submit of the Claude Code driver waits"),
        "{line}"
    );
}

#[test]
fn a_stop_asked_while_the_join_waits_stops_the_worker_promptly() {
    let (top, run, bin) = (
        repo(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
    );
    assert!(
        !stop_waiting(run.path(), "never"),
        "no join waits: nothing is asked"
    );
    let worker = running(top.path(), run.path(), bin.path(), (60, 120));
    let mut m = kept(top.path(), run.path(), 120, now_ms());
    let at = run.path().to_owned();
    let stopper = std::thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(10);
        while waiting(&at).is_none() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        let said = waiting(&at).unwrap_or_default();
        (
            said,
            stop_waiting(&at, "stopped with the run by a signal (exit 130)"),
        )
    });
    let start = Instant::now();
    let (found, line) = join_now(&mut m, None);
    let (said, asked) = stopper.join().unwrap();
    worker.join().unwrap();
    let line = line.unwrap();
    assert!(asked, "the stop was not asked");
    assert!(
        said.starts_with("waiting on the change's mutants: up to ")
            && said.contains("their budget of 120s"),
        "{said}"
    );
    assert!(start.elapsed() < Duration::from_secs(20), "{line}");
    assert!(found.is_empty());
    assert!(
        line.contains(
            "stopped with the run by a signal (exit 130), before cargo-mutants wrote anything"
        ),
        "{line}"
    );
    assert!(gone(
        &std::fs::read_to_string(bin.path().join("cargo.pid")).unwrap()
    ));
}

#[test]
fn a_worker_that_already_ended_is_read_at_once_and_no_wait_is_said() {
    let (top, run, bin) = (
        repo(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
    );
    assert_eq!(
        work(
            top.path(),
            run.path(),
            &cargo(bin.path(), MISSED_BIG, 0, 2),
            30
        ),
        Came::Exited { code: Some(2) }
    );
    let mut m = kept(top.path(), run.path(), 600, now_ms());
    let start = Instant::now();
    let (found, line) = join_now(&mut m, None);
    assert!(start.elapsed() < Duration::from_secs(5), "{line:?}");
    assert_eq!(found.len(), 1, "{line:?}");
    assert!(
        !run.path().join("mutants").join("waiting").exists(),
        "a finished worker is not waited on"
    );
}

#[test]
fn a_launch_s_budget_and_time_are_kept_across_the_state_s_save_and_unkept_ones_are_not_written() {
    let m = Mutants {
        dir: "/r/mutants".into(),
        budget_secs: 600,
        launched_ms: 5,
        ..Mutants::default()
    };
    let kept: Mutants = serde_json::from_value(serde_json::to_value(&m).unwrap()).unwrap();
    assert_eq!((kept.budget_secs, kept.launched_ms), (600, 5));
    let unkept = serde_json::to_value(Mutants {
        dir: "/r/mutants".into(),
        ..Mutants::default()
    })
    .unwrap();
    assert!(
        unkept.get("budgetSecs").is_none() && unkept.get("launchedMs").is_none(),
        "{unkept}"
    );
}

#[test]
fn a_stop_is_asked_only_while_the_join_waits_on_a_worker_that_has_not_answered() {
    let run = crate::gate::tests::private_tmp::tempdir().unwrap();
    let dir = run.path().join("mutants");
    std::fs::create_dir(&dir).unwrap();
    assert!(!stop_waiting(run.path(), "why"), "no join waits");
    std::fs::write(dir.join("waiting"), "waiting on the change's mutants").unwrap();
    std::fs::write(dir.join(worker::RESULT), r#"{"ran":"missing"}"#).unwrap();
    assert!(!stop_waiting(run.path(), "why"), "the worker answered");
    assert!(!dir.join(worker::STOP).exists());
    std::fs::remove_file(dir.join(worker::RESULT)).unwrap();
    assert!(stop_waiting(run.path(), "why"));
    assert_eq!(
        std::fs::read_to_string(dir.join(worker::STOP)).unwrap(),
        "why"
    );
}

#[test]
fn a_stop_asked_of_a_worker_that_is_gone_ends_the_wait_within_its_grace() {
    let (top, run) = (repo(), crate::gate::tests::private_tmp::tempdir().unwrap());
    // Launched with ten minutes to wait, and no worker to answer.
    std::fs::create_dir_all(run.path().join("mutants")).unwrap();
    let mut m = kept(top.path(), run.path(), 600, now_ms());
    let at = run.path().to_owned();
    let stopper = std::thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(10);
        while waiting(&at).is_none() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        stop_waiting(&at, "stopped with the run by a signal (exit 130)")
    });
    let start = Instant::now();
    let (_, line) = join_now(&mut m, None);
    assert!(stopper.join().unwrap(), "the stop was not asked");
    let line = line.unwrap();
    assert!(start.elapsed() < Duration::from_secs(40), "{line}");
    assert!(line.contains("did not answer a stop"), "{line}");
    // The join's own stop, past the wait, kept the stop the driver asked and its why.
    assert_eq!(
        std::fs::read_to_string(run.path().join("mutants").join(worker::STOP)).unwrap(),
        "stopped with the run by a signal (exit 130)"
    );
}

/// A stop asked with less than the stop's grace left of the wait ends the wait when the wait
/// would have ended, never later: the grace shortens a wait, it does not stretch one.
#[test]
fn a_stop_with_less_than_its_grace_left_ends_the_wait_when_it_would_have_ended() {
    let (top, run) = (repo(), crate::gate::tests::private_tmp::tempdir().unwrap());
    std::fs::create_dir_all(run.path().join("mutants")).unwrap();
    let mut m = launched(top.path(), run.path());
    let at = run.path().to_owned();
    // Asks the stop once the join waits, then times the wait from there to its end: the join
    // stops saying it waits when it no longer does.
    let stopper = std::thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(10);
        while waiting(&at).is_none() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(stop_waiting(
            &at,
            "stopped with the run by a signal (exit 130)"
        ));
        let asked = Instant::now();
        while waiting(&at).is_some() && asked.elapsed() < Duration::from_secs(30) {
            std::thread::sleep(Duration::from_millis(10));
        }
        asked.elapsed()
    });
    // One second to wait, of a grace of ten.
    drop(super::super::join(&mut m, Duration::from_secs(1)));
    let waited = stopper.join().unwrap();
    assert!(waited < Duration::from_secs(5), "{waited:?}");
}
