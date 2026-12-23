//! The worker joined when the lens rounds end: its result read, or — once the wait ends
//! ([`super::wait`]: its own budget spent, or the most one submit waits) — a stop asked of it by a
//! file it watches, so it stops cargo-mutants' group itself and no process id read from disk is
//! ever signalled on a guess; then the outcomes read as far as cargo-mutants got.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::Value;

use super::super::lines::Lines;
use super::plan::Plan;
use super::wait::{WAITING, Wait};
use super::worker::{self, Came};
use super::{Answer, Mutants, not_run};

/// How long a worker asked to stop has to stop cargo-mutants and write its result.
const STOP_GRACE: Duration = Duration::from_secs(10);
const POLL: Duration = Duration::from_millis(200);

/// Joins a launched worker: waits as `wait` says, asks it to stop past that, and returns the
/// survivors' findings and the line the report says of the run. Nothing when none was launched.
/// How a run fell short of what it was to run is kept in [`Mutants::short`], and how much of the
/// change it answered for in [`Mutants::answer`].
pub(crate) fn join_within(m: &mut Mutants, wait: Wait) -> (Vec<Value>, Option<String>) {
    if !m.running() {
        return (Vec::new(), None);
    }
    m.joined = true;
    let (found, line, (short, answer)) = joined(m, wait);
    let left = super::left::said(Path::new(&m.dir), STOP_GRACE);
    let line = match line {
        Some(l) if !left.is_empty() => Some(format!("{l}; {}", left.join("; "))),
        line => line,
    };
    m.answer = answer;
    if let (true, Some(line)) = (short, &line) {
        m.short.clone_from(line);
    }
    (found, line)
}

/// [`join_within`] waiting at most `wait`, as a run whose launch was not kept is waited for.
#[cfg(test)]
pub(crate) fn join(m: &mut Mutants, wait: Duration) -> (Vec<Value>, Option<String>) {
    join_within(
        m,
        Wait {
            at_most: wait,
            by: super::wait::By::Legacy,
            budget_secs: 0,
        },
    )
}

/// What a launched run came to, whether it fell short of what it was to run, and how much of the
/// change it answered for.
fn joined(m: &Mutants, wait: Wait) -> (Vec<Value>, Option<String>, (bool, Answer)) {
    let dir = PathBuf::from(&m.dir);
    let came = waited(&dir, wait).or_else(|| stop(&dir));
    // Why it was stopped, said beside what it got that far.
    let stopped = matches!(came, Some(Came::Stopped)).then(|| stopped_why(&dir, wait));
    let plan = Plan::read(&dir).unwrap_or_default();
    let read = match super::said::read(&plan, &dir) {
        Ok(Some(read)) => read,
        Ok(None) => {
            if matches!(came, Some(Came::NoMutants)) {
                return (
                    Vec::new(),
                    Some(NONE_IN_CHANGE.into()),
                    (false, Answer::Whole),
                );
            }
            let why = match &stopped {
                Some(why) => format!("{why}, before cargo-mutants wrote anything"),
                None => why_none(came.as_ref(), &dir),
            };
            return (Vec::new(), Some(not_run(&why)), (true, Answer::Nothing));
        }
        Err(e) => {
            return (
                Vec::new(),
                Some(format!(
                    "mutants of the change ran, but their outcomes could not be read: {e}"
                )),
                (true, Answer::Nothing),
            );
        }
    };
    let lines = match crate::git::zero_context_diff(
        Path::new(&m.top),
        crate::git::Since::of(&m.base, m.exact),
    ) {
        Ok(d) => Lines::parse(&d),
        Err(e) => {
            return (
                Vec::new(),
                Some(format!(
                    "mutants of the change wrote outcomes, but the change's lines could not be read ({e}): no survivor was kept"
                )),
                (true, Answer::Nothing),
            );
        }
    };
    let (found, line, short) =
        super::said::said((&plan, &read), &m.workspace, &lines, came.as_ref());
    let line = match (line, stopped) {
        (Some(l), Some(why)) => Some(format!("{l} ({why})")),
        (line, _) => line,
    };
    let answer = how_much(short, &plan, read.tested);
    (found, line, (short, answer))
}

/// How much of the change a run that `tested` so many answered for: a sample of `plan`'s mutants,
/// though it ran to its end, is as much of them as its budget held.
pub(super) fn how_much(short: bool, plan: &Plan, tested: u32) -> Answer {
    let chosen: u32 = plan.runs.iter().map(|run| run.chosen).sum();
    if !short && chosen >= plan.found {
        Answer::Whole
    } else if tested == 0 {
        Answer::Nothing
    } else {
        Answer::Part
    }
}

/// The worker's result: at once when it has one, else within `wait`, the join saying meanwhile
/// that it waits ([`WAITING`]).
fn waited(dir: &Path, wait: Wait) -> Option<Came> {
    if let Some(came) = wait_for(dir, Duration::ZERO) {
        return Some(came);
    }
    let said = dir.join(WAITING);
    // Unsaid, the wait is the same: only the native driver's progress line is lost.
    drop(std::fs::write(&said, wait.said()));
    let came = answered(dir, wait.at_most);
    drop(std::fs::remove_file(&said));
    came
}

/// The worker's result within `wait`, or within [`STOP_GRACE`] once a stop was asked of it
/// ([`super::stop_waiting`]): a worker that is gone does not hold a stopped run for the rest of
/// its budget.
fn answered(dir: &Path, wait: Duration) -> Option<Came> {
    let mut until = Instant::now() + wait;
    let mut asked = false;
    loop {
        if let Ok(text) = std::fs::read_to_string(dir.join(worker::RESULT)) {
            return serde_json::from_str(&text).ok();
        }
        if !asked && dir.join(worker::STOP).exists() {
            asked = true;
            until = until.min(Instant::now() + STOP_GRACE);
        }
        if Instant::now() >= until {
            return None;
        }
        std::thread::sleep(POLL);
    }
}

/// Why a worker that answered `Stopped` was: the line a stop asked by the driver wrote
/// ([`super::stop_waiting`]), else the join's own.
fn stopped_why(dir: &Path, wait: Wait) -> String {
    std::fs::read_to_string(dir.join(worker::STOP))
        .ok()
        .map(|l| l.trim().to_owned())
        .filter(|l| !l.is_empty())
        .unwrap_or_else(|| wait.stopped())
}

/// The line of a change in which cargo-mutants found no mutant: an answer, not a shortfall.
/// cargo-mutants says the same when the diff's paths miss the workspace root (node #624), so the
/// line names that check for a change that rewrote function bodies.
const NONE_IN_CHANGE: &str = "mutants of the change: cargo-mutants found no mutant in the change — if it rewrote function bodies, check the diff's paths against the workspace root (node #624)";

/// The join the rounds' end makes: until the worker ends or its budget is spent, and at most
/// `step` when the driver bounds its submits ([`super::wait`]).
pub(crate) fn join_now(m: &mut Mutants, step: Option<Duration>) -> (Vec<Value>, Option<String>) {
    let wait = Wait::of(m, super::wait::now_ms(), step);
    join_within(m, wait)
}

/// Stops a worker that was launched and never joined (the run ended before its rounds did), and
/// says what it left, as the join would.
pub(crate) fn abandon(m: &mut Mutants) -> Vec<String> {
    if !m.running() {
        return Vec::new();
    }
    m.joined = true;
    let dir = PathBuf::from(&m.dir);
    if wait_for(&dir, Duration::ZERO).is_none() {
        stop(&dir);
    }
    super::left::said(&dir, STOP_GRACE)
        .into_iter()
        .map(|n| format!("mutants of the change, abandoned with the run: {n}"))
        .collect()
}

/// Asks the worker to stop, unless a stop was asked already, and waits [`STOP_GRACE`] for what it
/// then wrote.
fn stop(dir: &Path) -> Option<Came> {
    let stop = dir.join(worker::STOP);
    if !stop.exists() && std::fs::write(&stop, "").is_err() {
        return None;
    }
    wait_for(dir, STOP_GRACE)
}

fn why_none(came: Option<&Came>, dir: &Path) -> String {
    match came {
        Some(Came::Missing) => "cargo-mutants is not installed where the gate's cargo runs".into(),
        Some(Came::TimedOut { secs }) => format!(
            "their budget ran out after {secs}s before any outcome: the listing and the unmutated baseline did not finish within it, so no mutant was tested"
        ),
        Some(Came::Stopped) => "stopped before cargo-mutants wrote anything".into(),
        Some(Came::NoMutants) => "cargo-mutants found no mutant in the change's lines".into(),
        Some(Came::Broken { message }) => message.clone(),
        Some(Came::Exited { code }) => format!("cargo-mutants exited ({code:?}) without outcomes"),
        None => {
            let log = dir.join(worker::ERR);
            let last =
                super::super::check::last_line(&std::fs::read_to_string(&log).unwrap_or_default());
            // cargo-mutants runs in a session of its own, which only the worker stops: with the
            // worker gone it may outlive the review, and no process id is signalled from here.
            format!(
                "the worker wrote no result and did not answer a stop (its last word: {last}; its log: {}), so cargo-mutants may still be running, unwatched and with no budget, writing into {}",
                log.display(),
                dir.display()
            )
        }
    }
}

/// The worker's result, once it wrote one within `wait`.
pub(super) fn wait_for(dir: &Path, wait: Duration) -> Option<Came> {
    let until = Instant::now() + wait;
    loop {
        if let Ok(text) = std::fs::read_to_string(dir.join(worker::RESULT)) {
            return serde_json::from_str(&text).ok();
        }
        if Instant::now() >= until {
            return None;
        }
        std::thread::sleep(POLL);
    }
}
