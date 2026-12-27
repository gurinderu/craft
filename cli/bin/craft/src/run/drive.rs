//! The loop of `craft review run` (realm @nick/craft, nodes #453, #499): start or resume, then
//! rounds of tasks and submits until the binary is done. It holds no review logic: what to ask,
//! of which model, in which shape and what the answers mean are all the binary's.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use craft_agent::codex::Codex;
use craft_agent::pace::Pace;
use craft_agent::pi::Pi;
use craft_review::cancel::Cancel;
use craft_review::filing::StopCause;
use craft_step::claude::lock::Held;
use serde_json::Value;
use tokio::runtime::{Handle, RuntimeFlavor};
use tokio::task::block_in_place;

use super::HostKind;
use super::ending::{Caught, Ending, recovered};
use super::events::Event;
use super::lock::{Busy, Failed};
use super::preflight::{Checked, Preflight};
use super::protocol::{Lifecycle, Protocol, Said};
use super::refiled::Refusal;
use super::round::{RoundCtx, RoundResult, run_round};
use super::task::{Task, tasks_of};
use super::telemetry::Lost;
use super::untaken::Untaken;

/// A backstop only — the binary decides when the run is done: sixteen steps, each asked at most
/// three times, and three spare (integrations/shared/cli-review-commands.mjs, `MAX_ROUNDS`).
pub(crate) const MAX_ROUNDS: usize = 51;

/// The phase named once a start can no longer be refused on what it was asked, its gate under way:
/// a host whose call returns when the run has begun waits for it, or for the run directory
/// (integrations/shared/craft-run-events.mjs, `begun`).
const PREPARE: &str = "prepare";

/// What the loop runs with.
pub(crate) struct Driver<'a, P> {
    pub(crate) proto: &'a P,
    pub(crate) round: RoundCtx<'a>,
    /// How to run this command again on a run, as a resume hint names it.
    pub(crate) again: &'a dyn Fn(&str) -> String,
}

impl<P> Driver<'_, P> {
    pub(crate) fn log(&self, line: &str) {
        (self.round.log)(line);
    }

    fn emit(&self, event: Event) {
        (self.round.emit)(event);
    }
}

impl<P: Protocol> Driver<'_, P> {
    pub(crate) fn hint(&self, run: &Path) -> String {
        let run = run.display().to_string();
        P::Life::hint(&run, &(self.again)(&run))
    }
}

/// What the loop has gathered over the run.
#[derive(Debug, Default)]
pub(crate) struct Running {
    pub(crate) run: Option<PathBuf>,
    pub(crate) agents: u64,
    /// Each dead task's last error line, and how many said it.
    pub(crate) said: HashMap<String, u64>,
    /// Why each task that answered it could not look could not, and how many said it.
    pub(crate) blocked: HashMap<String, u64>,
    /// A round in which no task answered.
    pub(crate) all_died: bool,
    pub(crate) lost: Lost,
    pub(crate) limit: Option<String>,
    /// The error of a step that failed while the run still had work it would have handed out: the
    /// answer says why that work was not done.
    pub(crate) failed_step: Option<String>,
    /// A line the record of a stopped run carries beside its cause: the model the preflight saw
    /// refused, and why (`preflight.rs`).
    pub(crate) stop_line: Option<String>,
    /// Why the review's round link could not be left when the loop stopped it (realm
    /// @nick/craft, node #982).
    pub(crate) unlinked: Option<String>,
}

impl Running {
    /// A line of what filing a stopped run did not land, noted: its telemetry, but a round link
    /// that could not be left apart, as no record of the store (realm @nick/craft, node #982).
    pub(crate) fn note_filed(&mut self, line: String, log: &dyn Fn(&str)) {
        if line.starts_with(craft_review::rereview::interrupted::NOT_LEFT) {
            log(&format!("⚠️ {line}"));
            self.unlinked = Some(line);
        } else {
            self.lost.note_line(line, log);
        }
    }
}

/// Emits [`Event::Degraded`] for each note in `step["degraded"]`; the driver's emission wrapper
/// suppresses notes already emitted in this process.
fn emit_step_degraded<P>(d: &Driver<'_, P>, step: &Value) {
    let Some(notes) = step.get("degraded").and_then(Value::as_array) else {
        return;
    };
    for note in notes
        .iter()
        .filter_map(Value::as_str)
        .map(str::trim)
        .filter(|n| !n.is_empty())
    {
        d.emit(Event::Degraded {
            note: note.to_owned(),
        });
    }
}

pub(crate) fn is_done(step: &Value) -> bool {
    step.get("done").and_then(Value::as_bool) == Some(true)
}

/// From the start (or the resume) to the step that ends the run.
pub(crate) async fn steps<P: Protocol>(
    d: &Driver<'_, P>,
    resume: Option<&Path>,
    r: &mut Running,
) -> Ending {
    let emitted_degraded = Mutex::new(HashSet::<String>::new());
    let emit = |event: Event| {
        if let Event::Degraded { note } = &event {
            let fresh = emitted_degraded
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(note.trim().to_owned());
            if !fresh {
                return;
            }
        }
        (d.round.emit)(event);
    };
    let deduped = Driver {
        proto: d.proto,
        round: RoundCtx {
            emit: &emit,
            ..d.round.clone()
        },
        again: d.again,
    };
    let ending = run_steps(&deduped, resume, r).await;
    if resume.is_some()
        && let Ending::Finished(step) = &ending
    {
        emit_step_degraded(&deduped, step);
    }
    ending
}

/// [`steps`] behind its process-wide degraded-event deduplicator.
async fn run_steps<P: Protocol>(
    d: &Driver<'_, P>,
    resume: Option<&Path>,
    r: &mut Running,
) -> Ending {
    let name = P::Life::NAME;
    d.emit(Event::Phase {
        name: if resume.is_some() { "resume" } else { "start" }.into(),
    });
    let first = match resume {
        // Watched as any submit is: a resume that ends the rounds joins the mutants.
        Some(run) => submit(
            d,
            run,
            &Said {
                resume: true,
                ..Said::default()
            },
        ),
        None => start(d).map_err(Failed::from),
    };
    // A stopping signal that came while the binary opened the run ends it here, before any round:
    // a start it cut short asks for a fresh review, a resume for another resume.
    let signalled = *d.round.stop.borrow();
    let doing = if resume.is_some() { "resume" } else { "start" };
    let ending = |code, error| match resume {
        Some(_) => Ending::Signalled(code, Caught::Running),
        None => Ending::Signalled(code, Caught::Starting(error)),
    };
    let step = match (first, signalled) {
        (Ok(s), _) => s,
        (Err(Failed { error: e, .. }), Some(code)) => return ending(code, Some(format!("{e:#}"))),
        (Err(Failed { error: e, held }), None) => {
            // A resume whose response was lost is recovered as any lost step is, whatever the
            // kind, unless another process's lock kept it from running at all.
            if let Some(run) = resume {
                // No run directory there — none, a file, or one that cannot be searched: nothing to
                // recover, file or resume.
                if !run.is_dir() {
                    return Ending::NoRun(format!(
                        "{name} could not resume: there is no run directory at {} ({e:#})",
                        run.display()
                    ));
                }
                // A resume the binary refused having taken nothing of the run is answered as that
                // refusal, never recovered as a lost step: nothing filed or marked.
                if e.is::<Untaken>() && !P::Life::answered_by_status(&e) {
                    return Ending::Declined(format!("{name} could not resume: {e:#}"), e);
                }
                r.run = Some(run.to_owned());
                if e.is::<Busy>() {
                    return busy::<P>(run, doing, &e);
                }
                // Under the lock the resume failed holding: no other process moves the run on
                // before its recovery (realm @nick/craft, node #893).
                return recovered(d, run, (&format!("{e:#}"), held), r);
            }
            return Ending::Stopped(format!("{name} could not {doing}: {e:#}"), StopCause::Start);
        }
    };
    let Some(run) = step.get("run").and_then(Value::as_str).map(PathBuf::from) else {
        return Ending::Stopped(
            format!("{name} could not {doing}: the step names no run directory"),
            StopCause::Start,
        );
    };
    d.log(&format!("run={}", run.display()));
    d.emit(Event::RunIdentified {
        run: run.display().to_string(),
        repo: Some(
            step.get("repo")
                .and_then(Value::as_str)
                .map_or_else(|| d.round.repo.display().to_string(), str::to_owned),
        ),
    });
    r.run = Some(run.clone());
    if resume.is_some() {
        emit_step_degraded(d, &step);
    }
    r.lost.heard(&step, &|l| d.log(l));
    if let Some(line) = step.get("worktree").and_then(Value::as_str) {
        d.log(line);
    }
    // A step that already finished the run (a resume whose join the signal cut short) is answered
    // finished, as the rounds answer one.
    if let Some(code) = signalled
        && !P::Life::terminal(&step)
    {
        return ending(code, None);
    }
    // The tasks run where the run reviews: craft's own worktree of the PR given, or on a resume
    // the checkout the run recorded (realm `@nick/craft`, node #517).
    let (host, repo, switched_server) = match host_there(d, &run, &step).await {
        Ok(there) => there,
        Err(ending) => return ending,
    };
    drive_there(d, host, &repo, &run, step, r, switched_server).await
}

/// Finishes `steps` against the resolved repository `repo`, shutting down a worktree-specific
/// ephemeral OpenCode server once rounds end.
async fn drive_there<P: Protocol>(
    d: &Driver<'_, P>,
    host: super::host::Host,
    repo: &Path,
    run: &Path,
    step: Value,
    r: &mut Running,
    switched_server: bool,
) -> Ending {
    let host = if P::Life::terminal(&step) {
        host
    } else {
        identified(d, host, repo).await
    };
    let there = Driver {
        proto: d.proto,
        round: RoundCtx {
            host: &host,
            repo,
            ..d.round.clone()
        },
        again: d.again,
    };
    let ending = rounds(&there, run, step, r).await;
    if switched_server {
        host.shutdown_server().await;
    }
    ending
}

/// The host as it runs where the run reviews, which the open `step` of `run` names, and that
/// checkout (plus whether a fresh ephemeral server was started for the worktree); how the run ends
/// when its tasks cannot run there.
async fn host_there<P: Protocol>(
    d: &Driver<'_, P>,
    run: &Path,
    step: &Value,
) -> Result<(super::host::Host, PathBuf, bool), Ending> {
    let repo = step.get("repo").and_then(Value::as_str).map(PathBuf::from);
    let Some(repo) = repo.filter(|p| !same_dir(p, d.round.repo)) else {
        return Ok((d.round.host.clone(), d.round.repo.to_owned(), false));
    };
    match super::there::host_in(
        d.round.host,
        &repo,
        d.round.root,
        d.round.log,
        &d.round.stop,
    )
    .await
    {
        Ok(host) => {
            let switched = match (&d.round.host.opencode_server, &host.opencode_server) {
                (Some(old), Some(new)) => !std::sync::Arc::ptr_eq(old, new),
                (None, Some(_)) => true,
                _ => false,
            };
            if switched {
                d.round.host.shutdown_server().await;
            }
            if let Some(code) = *d.round.stop.borrow() {
                if switched {
                    host.shutdown_server().await;
                }
                return Err(Ending::Signalled(code, Caught::Running));
            }
            Ok((host, repo, switched))
        }
        Err(super::ReadyError::Signalled(code)) => Err(Ending::Signalled(code, Caught::Running)),
        Err(super::ReadyError::Refused(why)) => Err(Ending::Stopped(
            format!(
                "{} cannot run its tasks: {why}. The run is in {}. {}",
                P::Life::NAME,
                run.display(),
                d.hint(run)
            ),
            StopCause::Host,
        )),
    }
}

/// `host` with what it says of itself for the run's attempt lines ([`super::identity::of`]),
/// asked where its tasks run, `repo`, under the run's plugin root: once the run is open — a run its
/// start or resume refused asks its host nothing more — and before its first round, a stop meanwhile
/// ending the ask; a host that could not say noted once.
async fn identified<P: Protocol>(
    d: &Driver<'_, P>,
    mut host: super::host::Host,
    repo: &Path,
) -> super::host::Host {
    let mut stop = d.round.stop.clone();
    let asked = tokio::select! {
        id = super::identity::of(&host, (repo, d.round.root)) => Some(id),
        // Dropped, the ask's processes are stopped with their group.
        _ = super::wait_stop(&mut stop) => None,
    };
    // A stopped ask is no host that could not say: the run ends before any task, and says why.
    let Some(asked) = asked else {
        host.identity = super::identity::Identity::known(host.identity.version.clone());
        return host;
    };
    host.identity = asked;
    if let Some(note) = host.identity.note(&host) {
        d.log(&format!("⚠️ {note}"));
    }
    host
}

/// The run opened by the binary, a stopping signal meanwhile cutting its gate, sources and
/// consumers list short (realm @nick/craft, node #544): the start blocks this thread, so the stop is
/// handed on by a task the runtime's workers run — on a multi-threaded runtime, which `main`'s is;
/// on a current-thread one the stop is seen only once the start returns.
fn start<P: Protocol>(d: &Driver<'_, P>) -> anyhow::Result<Value> {
    let taken = || {
        d.emit(Event::Phase {
            name: PREPARE.into(),
        });
    };
    stoppable(d, |cancel| d.proto.start_watched(cancel, &taken))
}

/// `work` run on this thread, a stopping signal meanwhile handed on to it through the cancel it is
/// given — as [`start`] runs the start.
fn stoppable<P, T>(d: &Driver<'_, P>, work: impl FnOnce(&Cancel) -> T) -> T {
    let cancel = Cancel::default();
    let stopping = {
        let (cancel, mut stop) = (cancel.clone(), d.round.stop.clone());
        tokio::spawn(async move {
            if stop.wait_for(Option::is_some).await.is_ok() {
                cancel.cancel();
            }
        })
    };
    let done = match Handle::current().runtime_flavor() {
        // Off its worker's queue, so no task waiting there is held behind it.
        RuntimeFlavor::MultiThread => block_in_place(|| work(&cancel)),
        RuntimeFlavor::CurrentThread | _ => work(&cancel),
    };
    stopping.abort();
    done
}

/// A round's answers handed in, the loop saying what the step waits on meanwhile and handing a
/// stopping signal on to it ([`super::waits`]); off the worker's queue like the start.
fn submit<P: Protocol>(d: &Driver<'_, P>, run: &Path, said: &Said) -> super::lock::Stepped<Value> {
    let heard = |line: &str| {
        d.emit(Event::Phase {
            name: "mutants".into(),
        });
        d.log(line);
    };
    let watch = super::waits::Watch {
        stop: &d.round.stop,
        said: &heard,
    };
    match Handle::current().runtime_flavor() {
        RuntimeFlavor::MultiThread => block_in_place(|| d.proto.submit_watched(run, said, &watch)),
        RuntimeFlavor::CurrentThread | _ => d.proto.submit_watched(run, said, &watch),
    }
}

/// Whether `a` and `b` are one directory: compared resolved, so a symlinked path (macOS's `/var`)
/// or a relative one names the checkout it points at; as given when either cannot be resolved.
fn same_dir(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

/// Rounds of tasks and submits from `at` until the binary is done.
async fn rounds<P: Protocol>(
    d: &Driver<'_, P>,
    run: &Path,
    mut at: Value,
    r: &mut Running,
) -> Ending {
    let mut last_phase = String::new();
    let name = P::Life::NAME;
    // A resume starts at the widths the run reached (realm @nick/craft, node #889).
    let mut pace = super::paced::load(run, d.round.concurrency, d.round.log);
    if let Some(base) = d.round.backoff.or_else(super::paced::backoff_set) {
        pace = pace.backing_off(base);
    }
    let mut preflight = Preflight::new(d.round.preflight);
    for round in 1.. {
        if P::Life::terminal(&at) {
            return Ending::Finished(at);
        }
        if round > MAX_ROUNDS {
            let hint = d.hint(run);
            return Ending::Stopped(
                format!(
                    "{name} gave up after {MAX_ROUNDS} rounds; the run is in {}. {hint}",
                    run.display()
                ),
                StopCause::Rounds,
            );
        }
        let tasks = match tasks_of(&at) {
            Ok(t) => t,
            // The step went through, its lock let go: the recovery takes the lock itself.
            Err(e) => return recovered(d, run, (&e, None), r),
        };
        let phase = at.get("phase").and_then(Value::as_str).unwrap_or_default();
        // Each model the round's tasks name is tried before the first of them is dispatched
        // (realm @nick/craft, node #923).
        let (res, kept_before) = match run_checked(
            d,
            run,
            (round, phase, &tasks),
            (&mut preflight, &mut pace, &mut last_phase, r),
        )
        .await
        {
            Ok(done) => done,
            Err(code) => return Ending::Signalled(code, Caught::Running),
        };
        // A stopping signal cut the round short (its tasks' groups stopped): nothing is submitted,
        // and the round's degraded notes wait in the run beside the answers that landed.
        if let Some(code) = *d.round.stop.borrow() {
            keep_remaining(d, run, &res.degraded, &kept_before, None);
            return Ending::Signalled(code, Caught::Running);
        }
        let said = heard(r, res);
        // Not logged in: no task can answer, so nothing is submitted; a resume hands the step's
        // missing answers out again.
        if let Some(login) = said.1 {
            keep_remaining(d, run, &said.0.degraded, &kept_before, None);
            let hint = d.hint(run);
            return Ending::Stopped(
                format!("{login}. The run is in {}. {hint}", run.display()),
                StopCause::Host,
            );
        }
        match submit(d, run, &said.0) {
            Ok(step) => {
                r.lost.heard(&step, &|l| d.log(l));
                at = step;
            }
            Err(Failed { error: e, held }) => {
                // The submit may have failed before its state held the notes: they wait in the
                // run for the step that comes next — under the lock the submit failed holding, in
                // the file its recovery's refiling and a resume take; another process holding the
                // run (busy), set aside where no step holding it forgets them —, taken once with
                // the answers that landed.
                keep_remaining(d, run, &said.0.degraded, &kept_before, held.as_ref());
                if e.is::<Busy>() {
                    return busy_noting::<P>(run, "submit its round", &e, &said.0.degraded);
                }
                if let Some(refusal) = e.downcast_ref::<Refusal>() {
                    // The recovery that marked the run may not have filed its stop: the refusing
                    // submit filed it again, once, under the same hold.
                    for line in &refusal.filed.lost {
                        r.note_filed(line.clone(), &|l| d.log(l));
                    }
                    if let Some(line) = &refusal.filed.unlinked {
                        r.note_filed(line.clone(), &|l| d.log(l));
                    }
                    return Ending::Refused(refusal.to_string(), refusal.filed.line.clone());
                }
                // Under the lock the submit failed holding: no other process moves the run on
                // before its recovery (realm @nick/craft, node #893).
                return recovered(d, run, (&format!("{e:#}"), held), r);
            }
        }
    }
    Ending::Stopped(format!("{name} ran out of rounds"), StopCause::Rounds)
}

/// A round's tasks dispatched under `pace`: what its processes spent kept in the run's ledger,
/// and the pace's widths, when they moved, for a resume.
async fn dispatched<P>(
    d: &Driver<'_, P>,
    run: &Path,
    round: (&[Task], usize),
    pace: &mut Pace,
    r: &mut Running,
) -> RoundResult {
    let before = pace.widths();
    let res = round_of(&d.round, run, round, pace).await;
    for why in &res.ledger_errors {
        r.lost.note_line(why.clone(), &|l| d.log(l));
    }
    if pace.widths() != before
        && let Err(e) = super::paced::save(run, pace)
    {
        d.log(&format!(
            "⚠️ the run's pace could not be kept for its resume ({e}); a resume starts at {} at once",
            pace.ceiling()
        ));
    }
    res
}

/// A step that could not `doing` because another process held the run's lock past the wait
/// (`e`, [`Busy`]): it never ran, so the run is not recovered — nothing is filed or marked — and
/// is the other process's until it lets go.
fn busy<P: Protocol>(run: &Path, doing: &str, e: &anyhow::Error) -> Ending {
    busy_noting::<P>(run, doing, e, &[])
}

/// [`busy`], said by why the lock was not had (`why`): a recovery's, which the run's lock another
/// process held past the wait kept from running.
pub(super) fn busy_said<P: Protocol>(run: &Path, doing: &str, why: &str) -> Ending {
    busy_text::<P>(run, doing, why, &[])
}

/// [`busy`], with the degraded notes of the round it did not submit (`notes`) said in it, as they
/// wait in the run for the resume that takes its answers.
fn busy_noting<P: Protocol>(
    run: &Path,
    doing: &str,
    e: &anyhow::Error,
    notes: &[String],
) -> Ending {
    busy_text::<P>(run, doing, &format!("{e:#}"), notes)
}

/// The busy ending of a step that could not `doing` for `why`, the round's `notes` said in it.
fn busy_text<P: Protocol>(run: &Path, doing: &str, why: &str, notes: &[String]) -> Ending {
    let weaker = if notes.is_empty() {
        String::new()
    } else {
        format!(
            "; this round ran weaker than asked, as its notes kept in the run for the resume say: {}",
            notes.join("; ")
        )
    };
    Ending::Busy(format!(
        "{} could not {doing}: another process holds the run in {} ({why}); nothing was taken, filed or marked — try again once that process lets the run go{weaker}",
        P::Life::NAME,
        run.display()
    ))
}

/// Runs preflight and, unless it stopped the round or a signal arrived, dispatches `tasks`.
///
/// Persists degraded preflight, `prepare()`, and `AnsweredRefused` notes before recoverable answers
/// reach disk so a hard stop cannot lose them on resume (realm @nick/craft, nodes #996, #1051).
/// Returns `Err(code)` when a stopping signal arrived before dispatch; otherwise the round's result
/// and the degraded notes already on disk.
async fn run_checked<P: Protocol>(
    d: &Driver<'_, P>,
    run: &Path,
    (round, phase, tasks): (usize, &str, &[Task]),
    state: (&mut Preflight, &mut Pace, &mut String, &mut Running),
) -> Result<(RoundResult, Vec<String>), u8> {
    let (preflight, pace, last_phase, r) = state;
    match preflight.check(&d.round, tasks).await {
        Checked::Stop(res, line) => {
            let kept = keep_before_dispatch(d, run, &res.degraded);
            r.stop_line = line;
            Ok((*res, kept))
        }
        Checked::Go(notes) => {
            let mut kept = keep_before_dispatch(d, run, &notes);
            let stopped = *d.round.stop.borrow();
            if let Some(code) = stopped {
                return Err(code);
            }
            announce(d, (round, phase), tasks, last_phase);
            let mut res = dispatched(d, run, (tasks, round), pace, r).await;
            kept.extend(std::mem::take(&mut res.kept_degraded));
            res.degraded.splice(0..0, notes);
            Ok((res, kept))
        }
    }
}

/// Persists degraded preflight `notes` before dispatching tasks so a hard stop after an answer
/// reaches disk cannot lose them on resume (realm @nick/craft, node #996); returns the notes now on
/// disk.
fn keep_before_dispatch<P>(d: &Driver<'_, P>, run: &Path, notes: &[String]) -> Vec<String> {
    if notes.is_empty() {
        return Vec::new();
    }
    if keep(d, run, notes, None) {
        notes.to_vec()
    } else {
        Vec::new()
    }
}

/// Keeps only the notes in `notes` that were not already persisted (`already`), unless `held`
/// holds the run's lock (under which the run's own notes file takes every note).
fn keep_remaining<P>(
    d: &Driver<'_, P>,
    run: &Path,
    notes: &[String],
    already: &[String],
    held: Option<&Held>,
) {
    if held.is_some() {
        let _kept = keep(d, run, notes, held);
        return;
    }
    let remaining: Vec<String> = notes
        .iter()
        .filter(|n| !already.iter().any(|k| k.trim() == n.trim()))
        .cloned()
        .collect();
    let _kept = keep(d, run, &remaining, None);
}

/// The degraded notes of a round no submit carries, kept in the run for the next submit to take
/// (realm @nick/craft, node #752); notes that cannot be kept are said, so they are not lost unseen.
/// Under the run's lock (`held`), in the run's own notes file, which the next step holding it
/// reads — a recovery's refiling too; with no lock, set aside in a file of their own, which no
/// step holding the run forgets unread. Returns whether `notes` are empty or were written.
fn keep<P>(d: &Driver<'_, P>, run: &Path, notes: &[String], held: Option<&Held>) -> bool {
    let kept = match held {
        Some(_) => craft_step::noted::keep(run, notes),
        None => craft_step::noted::set_aside(run, notes).map(drop),
    };
    if let Err(e) = kept {
        let why = craft_step::left::chain(&e);
        d.log(&format!(
            "⚠️ the round's degraded notes could not be kept for the resume ({why}); a resumed run will not say them: {}",
            notes.join(" | ")
        ));
        return false;
    }
    true
}

/// A round's start, said: the phase when it moved, then the round and its tasks.
fn announce<P>(
    d: &Driver<'_, P>,
    (round, phase): (usize, &str),
    tasks: &[Task],
    last: &mut String,
) {
    if !phase.is_empty() && phase != last {
        phase.clone_into(last);
        d.emit(Event::Phase {
            name: phase.to_owned(),
        });
    }
    d.emit(Event::Round {
        round,
        phase: phase.to_owned(),
        tasks: tasks.len(),
    });
    let labels: Vec<&str> = tasks.iter().map(|t| t.label.as_str()).collect();
    let phase = if phase.is_empty() {
        String::new()
    } else {
        format!(" ({phase})")
    };
    d.log(&format!(
        "round {round}{phase}: {} task(s) — {}",
        tasks.len(),
        labels.join(", ")
    ));
}

/// A round counted into the run's: what the next submit says, and a missing login.
fn heard(r: &mut Running, res: RoundResult) -> (Said, Option<String>) {
    r.agents += res.dispatched;
    for line in res.errors {
        *r.said.entry(line).or_default() += 1;
    }
    for why in res.blocked {
        *r.blocked.entry(why).or_default() += 1;
    }
    r.all_died |= res.all_died;
    if res.limit.is_some() {
        r.limit.clone_from(&res.limit);
    }
    let said = Said {
        degraded: res.degraded,
        abandoned: res.abandoned,
        died: res.died,
        host_errors: res.host_errors,
        limit: res.limit,
        resume: false,
        agents: r.agents,
    };
    (said, res.login)
}

/// A round through the host's backend under `pace`, each process told the plugin root.
async fn round_of(
    ctx: &RoundCtx<'_>,
    run: &Path,
    round: (&[Task], usize),
    pace: &mut Pace,
) -> RoundResult {
    let tasks = round.0;
    let env = super::identity::task_env(ctx.root);
    let command = ctx.host.command.clone();
    match ctx.host.kind {
        HostKind::Agy => {
            run_round(super::host::agy(command, ctx.root), run, round, ctx, pace).await
        }
        HostKind::Codex => {
            let codex = Codex {
                command,
                env,
                ..Codex::default()
            };
            run_round(codex, run, round, ctx, pace).await
        }
        HostKind::Pi => {
            let pi = Pi {
                command,
                env,
                ..Pi::default()
            };
            run_round(pi, run, round, ctx, pace).await
        }
        HostKind::OpenCode if let Some(delegate) = &ctx.host.delegate => {
            delegate.name(tasks);
            run_round(delegate.clone(), run, round, ctx, pace).await
        }
        HostKind::OpenCode => {
            // Its tasks run as the host was asked what it is (`identity::Via`).
            let opencode = super::identity::Via::tasks(ctx.host, ctx.root, ctx.repo).opencode();
            run_round(opencode, run, round, ctx, pace).await
        }
    }
}
