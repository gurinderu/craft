//! Per-round durable task-attempt ledger coordinator (realm @nick/craft, node #954): appends a
//! `launched` line before each native process starts and pairs it with its completing `attempt`
//! line (written before any recoverable answer file lands), keeping append errors for the driver's
//! telemetry loss notes without blocking the run.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use craft_agent::Spent;
use craft_step::ledger::Line;

use super::attempt::{Placed, Said, attempt, launch, next_id, refused};
use super::host::Host;
use super::outcome::Outcome;
use super::task::Task;

#[derive(Default)]
struct State {
    /// Active launch ids per task id, FIFO: a task runs at most once at a time in `run_paced`, and
    /// each `Refused { again: true }` pops the front id while a re-launch pushes to the back.
    launches: HashMap<String, VecDeque<String>>,
    /// Distinct ledger write failures seen in this round, in order.
    errors: Vec<String>,
}

pub(super) struct RoundLedger {
    run: PathBuf,
    host: Host,
    meta: HashMap<String, (Task, Placed)>,
    state: Mutex<State>,
}

impl RoundLedger {
    pub(super) fn new(
        run: &Path,
        host: Host,
        tasks: &[Task],
        ran: &[usize],
        placed: &[Placed],
    ) -> Arc<Self> {
        let meta = ran
            .iter()
            .zip(placed)
            .filter_map(|(&i, p)| {
                let task = tasks.get(i)?;
                Some((task.id.clone(), (task.clone(), p.clone())))
            })
            .collect();
        Arc::new(Self {
            run: run.to_path_buf(),
            host,
            meta,
            state: Mutex::new(State::default()),
        })
    }

    fn append_locked(run: &Path, state: &mut State, line: Line) {
        if let Some(why) = craft_step::ledger::unwritten(run, &[line])
            && !state.errors.contains(&why)
        {
            state.errors.push(why);
        }
    }

    /// Appends a durable `launched` line before the host spawns `task_id`'s process.
    pub(super) fn record_launch(&self, task_id: &str) {
        let Some((task, placed)) = self.meta.get(task_id) else {
            return;
        };
        let attempt_id = next_id();
        let line = launch(task, (&self.host, placed), attempt_id.clone());
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        Self::append_locked(&self.run, &mut state, line);
        state
            .launches
            .entry(task_id.to_owned())
            .or_default()
            .push_back(attempt_id);
    }

    /// Appends the `refused` completion line for an attempt the pace is asking again.
    pub(super) fn record_refused(&self, task_id: &str, spent: Spent) {
        let Some((task, placed)) = self.meta.get(task_id) else {
            return;
        };
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let attempt_id = state
            .launches
            .get_mut(task_id)
            .and_then(VecDeque::pop_front);
        let line = refused(task, (&self.host, placed), spent, attempt_id);
        Self::append_locked(&self.run, &mut state, line);
    }

    /// Appends the final `attempt` line for `task` before any recoverable answer file is written.
    pub(super) fn record_completion(
        &self,
        task: &Task,
        placed: &Placed,
        said: &Said,
        outcome: &Outcome,
    ) {
        if matches!(outcome, Outcome::NotStarted) {
            return;
        }
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let attempt_id = state
            .launches
            .get_mut(&task.id)
            .and_then(VecDeque::pop_front);
        if let Some(line) = attempt(task, (&self.host, placed), said, outcome, attempt_id) {
            Self::append_locked(&self.run, &mut state, line);
        }
    }

    /// Returns distinct ledger append errors seen during this round.
    pub(super) fn take_errors(&self) -> Vec<String> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::take(&mut state.errors)
    }
}
