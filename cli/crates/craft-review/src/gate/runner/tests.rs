use std::time::{Duration, Instant};

use super::*;
#[cfg(unix)]
use crate::gate::tests::HANGS;
#[cfg(unix)]
use crate::gone::{gone, pid_written, zombie};

fn runner(dir: &Path) -> Runner {
    Runner::new(Duration::from_secs(30), None, dir.join("out"))
}

/// The pid a tool left in `file`.
#[cfg(unix)]
fn pid_in(file: &Path) -> i32 {
    std::fs::read_to_string(file)
        .unwrap()
        .trim()
        .parse()
        .unwrap()
}

#[test]
fn a_program_not_on_the_path_is_missing() {
    let d = tempfile::tempdir().unwrap();
    let ran = runner(d.path()).run(d.path(), "craft-no-such-tool", &[]);
    assert_eq!(ran, Ran::Missing);
}

#[test]
fn a_working_directory_that_is_gone_is_no_missing_program() {
    let d = tempfile::tempdir().unwrap();
    let gone = d.path().join("removed-worktree");
    let ran = runner(d.path()).run(&gone, "sh", &["-c", "true"]);
    let Ran::Broken(why) = ran else {
        panic!("{ran:?}");
    };
    assert!(why.contains("does not exist"), "{why}");
    assert!(why.contains("removed-worktree"), "{why}");
}

#[cfg(unix)]
#[test]
fn a_stop_kills_the_running_tool_with_its_group_and_starts_no_other() {
    let d = tempfile::tempdir().unwrap();
    let cancel = crate::cancel::Cancel::default();
    let r = runner(d.path()).stopped_by(cancel.clone());
    let pid = d.path().join("child.pid");
    let script = format!(
        "sleep 30 & echo $! > '{0}.tmp'; mv '{0}.tmp' '{0}'; wait",
        pid.display()
    );
    // The stop comes once the tool runs with its child, however long the machine takes to start
    // them; from then on only the kill ends the tool before its child's 30 s.
    let written = pid.clone();
    let stopper = std::thread::spawn(move || {
        let bound = Instant::now() + Duration::from_secs(20);
        while !written.exists() && Instant::now() < bound {
            std::thread::sleep(Duration::from_millis(10));
        }
        let at = Instant::now();
        cancel.cancel();
        at
    });
    let ran = r.run(d.path(), "sh", &["-c", &script]);
    let ended = Instant::now();
    let took = ended.saturating_duration_since(stopper.join().unwrap());
    assert!(took < Duration::from_secs(15), "{took:?}");
    assert_eq!(ran, Ran::Broken(crate::cancel::STOPPED.into()));
    // The group's other member, the sleep, was killed with its leader.
    let pid = pid_in(&pid);
    assert!(gone(pid), "the tool's child {pid} outlived the stop");
    assert_eq!(
        r.run(d.path(), "sh", &["-c", "true"]),
        Ran::Broken(crate::cancel::STOPPED.into())
    );
}

#[cfg(unix)]
#[test]
fn a_tool_that_exits_leaving_a_child_leaves_the_child_running() {
    // A server a tool starts for later (an sccache server through RUSTC_WRAPPER) is not the
    // gate's to kill once the tool exited: only a stop or the budget kills the group.
    let d = tempfile::tempdir().unwrap();
    let pid = d.path().join("child.pid");
    let script = format!(
        "sleep 30 >/dev/null 2>&1 & echo $! > '{}'; echo done",
        pid.display()
    );
    let ran = runner(d.path()).run(d.path(), "sh", &["-c", &script]);
    let pid = nix::unistd::Pid::from_raw(pid_in(&pid));
    // A kill is not seen at once: alive still after a while is alive.
    std::thread::sleep(Duration::from_millis(300));
    let alive = nix::sys::signal::kill(pid, None).is_ok() && !zombie(pid.as_raw());
    // Not left behind by the test, whatever the verdict.
    nix::sys::signal::kill(pid, nix::sys::signal::Signal::SIGKILL).unwrap_or(());
    let Ran::Exited { ok: true, out, .. } = ran else {
        panic!("{ran:?}");
    };
    assert_eq!(out, "done\n");
    assert!(
        alive,
        "the tool's child {pid} was killed after the tool exited"
    );
}

#[cfg(unix)]
#[test]
fn the_budget_kills_the_running_tool_with_its_group() {
    // The budget counts from the runner's making, so on a loaded host it can run out before the
    // tool has started its child: such a try kills nothing the test can name, and is made again
    // with a longer budget, each far short of the child's minute.
    for budget in [1, 4, 16].map(Duration::from_secs) {
        let d = tempfile::tempdir().unwrap();
        let pid = d.path().join("child.pid");
        let r = Runner::new(budget, None, d.path().join("out"));
        let script = format!(
            "sleep 60 & echo $! > '{0}.tmp'; mv '{0}.tmp' '{0}'; wait",
            pid.display()
        );
        let ran = r.run(d.path(), "sh", &["-c", &script]);
        assert!(matches!(ran, Ran::TimedOut(_)), "{ran:?}");
        let Some(pid) = pid_written(&pid, Duration::ZERO) else {
            continue;
        };
        assert!(gone(pid), "the tool's child {pid} outlived the budget");
        return;
    }
    panic!("the tool never started its child within the longest budget");
}

#[cfg(unix)]
#[test]
fn a_run_the_budget_never_let_start_names_the_budget_and_the_runs_that_spent_it() {
    let d = tempfile::tempdir().unwrap();
    let mut r = Runner::new(Duration::from_secs(1), None, d.path().join("out"));
    // The budget is the spending run's alone: until it starts the deadline stands an hour off, so
    // a loaded host's slow starts spend none of it, and that run is then given past the longest of
    // the short runs, so it is the longest named however long they took.
    r.deadline = Instant::now() + Duration::from_secs(3600);
    let mut longest = Duration::ZERO;
    for _ in 0..3 {
        let began = Instant::now();
        let ran = r.run(d.path(), "sh", &["-c", "true"]);
        longest = longest.max(began.elapsed());
        assert!(matches!(ran, Ran::Exited { ok: true, .. }), "{ran:?}");
    }
    // Each run's output is numbered from one, in the order the runs started.
    for n in 1..=3 {
        assert!(d.path().join(format!("out/{n}-sh.out")).is_file(), "{n}");
    }
    assert!(!d.path().join("out/0-sh.out").exists());
    r.deadline = Instant::now() + r.budget.max(longest + Duration::from_secs(1));
    assert!(matches!(
        r.run(d.path(), "sh", &["-c", HANGS]),
        Ran::TimedOut(_)
    ));
    let Ran::NotStarted(why) = r.run(d.path(), "sh", &["-c", "true"]) else {
        panic!("started past the budget");
    };
    assert!(
        why.starts_with(&format!(
            "the gate's 1s time budget was spent by `sh -c {HANGS}` ("
        )),
        "the longest first: {why}"
    );
    // Three named, the rest counted; each short run with the whole seconds it ran, no more than the
    // test saw it take — none on an idle host.
    let named: Vec<&str> = why
        .strip_suffix(" and 1 more")
        .unwrap_or_else(|| panic!("the rest counted: {why}"))
        .split(", ")
        .skip(1)
        .collect();
    assert_eq!(named.len(), 2, "three named: {why}");
    for run in named {
        let secs = run
            .strip_prefix("`sh -c true` (")
            .and_then(|s| s.strip_suffix("s)"))
            .and_then(|s| s.parse::<u64>().ok());
        assert!(secs.is_some_and(|s| s <= longest.as_secs()), "{why}");
    }
}

#[cfg(unix)]
#[test]
fn a_run_left_less_than_a_second_is_not_started_rather_than_cut_after_none() {
    let d = tempfile::tempdir().unwrap();
    let r = Runner::new(Duration::from_secs(3), None, d.path().join("out"));
    assert!(matches!(
        r.run(d.path(), "sh", &["-c", "sleep 2.3"]),
        Ran::Exited { ok: true, .. }
    ));
    let Ran::NotStarted(why) = r.run(d.path(), "sh", &["-c", "true"]) else {
        panic!("started with under a second left");
    };
    assert!(why.contains("`sh -c sleep 2.3` (2s)"), "{why}");
}

#[test]
fn a_tool_sees_the_callers_prompt_environment_unchanged() {
    // The gate runs the reviewed project's own tools and tests: craft's no-prompt environment is
    // for its own git only (realm @nick/craft, node #545).
    let d = tempfile::tempdir().unwrap();
    let ran = runner(d.path()).run(d.path(), "env", &[]);
    let Ran::Exited { ok: true, out, .. } = ran else {
        panic!("{ran:?}");
    };
    for var in ["SSH_ASKPASS_REQUIRE", "GIT_ASKPASS", "GIT_TERMINAL_PROMPT"] {
        let seen = out
            .lines()
            .find_map(|l| l.strip_prefix(&format!("{var}=")).map(str::to_owned));
        let callers = std::env::var(var).ok();
        assert_eq!(seen, callers, "{var}");
    }
}

#[test]
fn unstartable_respects_cancellation_for_every_ran_variant() {
    let exited = Ran::Exited {
        ok: false,
        code: Some(1),
        out: String::new(),
        err: String::new(),
    };
    assert!(Ran::Missing.unstartable(false));
    assert!(!Ran::Missing.unstartable(true));
    assert!(Ran::Broken("denied".into()).unstartable(false));
    assert!(!Ran::Broken("denied".into()).unstartable(true));
    assert!(!exited.unstartable(false));
    assert!(!Ran::TimedOut(Duration::from_secs(1)).unstartable(false));
    assert!(!Ran::NotStarted("spent".into()).unstartable(false));
}

#[test]
fn can_start_respects_budget_thresholds() {
    let d = tempfile::tempdir().unwrap();
    let zero = Runner::new(Duration::ZERO, None, d.path().join("out"));
    assert!(zero.too_short(Duration::ZERO));
    assert!(!zero.can_start());

    // Budget below 2 * START_MIN uses budget / 2 as the threshold.
    let short = Runner::new(Duration::from_millis(200), None, d.path().join("out"));
    assert!(!short.too_short(Duration::from_millis(100)));
    assert!(!short.too_short(Duration::from_millis(150)));
    assert!(short.too_short(Duration::from_millis(99)));

    // Budget above 2 * START_MIN caps the threshold at START_MIN (1s), and can_start rejects a
    // non-zero remaining time below START_MIN.
    let mut long = Runner::new(Duration::from_secs(30), None, d.path().join("out"));
    assert!(!long.too_short(Duration::from_secs(1)));
    assert!(long.too_short(Duration::from_millis(999)));
    assert!(long.can_start());
    long.deadline = Instant::now() + Duration::from_millis(500);
    assert!(!long.can_start());
}

#[test]
fn can_start_and_zero_cap_respect_cancellation() {
    let d = tempfile::tempdir().unwrap();
    let cancel = crate::cancel::Cancel::default();
    let stopped = runner(d.path()).stopped_by(cancel.clone());
    assert!(stopped.can_start());
    assert!(!stopped.cancel().is_cancelled());
    assert!(matches!(
        stopped.run_within(d.path(), "sh", &["-c", "true"], Duration::ZERO),
        Ran::NotStarted(_)
    ));
    cancel.cancel();
    assert!(stopped.cancel().is_cancelled());
    assert!(!stopped.can_start());
}
