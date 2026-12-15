//! The record of a run its host stopped driving before the binary finished it — `craft review run`
//! stopped by a host that is not logged in, by its rounds' backstop, or by a step it could not
//! read (realm @nick/craft, nodes #40, #499): INCOMPLETE, with why in `notRun` and the round,
//! scope and base its state holds, filed into the segment's checkpoints as a finished run's
//! record is.

use std::path::Path;

use serde_json::json;

use super::kept::load;
use super::{Filing, Record, Writer, file_record, keep};

/// The `notRun` line of a run its driver stopped before the binary finished it; the cause's line
/// follows it ([`StopCause::note`]).
pub const UNFINISHED: &str = "the craft binary did not finish the run";

/// Why the driver stopped a run the binary had not finished (realm @nick/craft, node #638): a
/// class, so the run store counts each cause as one row (`notRun` is tallied by exact line), the
/// same lines the Claude Code driver files (`content/parity/stop-causes.json`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopCause {
    /// The run could not be started or resumed.
    Start,
    /// The account's usage limit was reached.
    Limit,
    /// The pace gave up on a provider that kept refusing for its request rate
    /// (`craft_step::stop::RATE_GIVE_UP`; realm @nick/craft, node #921).
    Rate,
    /// The harness refused a command the driver ran the binary with.
    Harness,
    /// The host could not run the tasks: not logged in, not in the run's checkout, or the process
    /// a delegated host hands its tasks to stopped answering.
    Host,
    /// A step of the binary could not be read or handed in.
    Step,
    /// The driver's round backstop was reached.
    Rounds,
}

impl StopCause {
    /// The cause's `notRun` line.
    #[must_use]
    pub const fn note(self) -> &'static str {
        match self {
            Self::Start => "stopped: the run could not start or resume",
            Self::Limit => "stopped: the usage limit was reached",
            Self::Rate => "stopped: the provider kept refusing for its request rate",
            Self::Harness => "stopped: the harness refused a service command",
            Self::Host => "stopped: the host could not run the tasks",
            Self::Step => "stopped: a step of the binary was lost",
            Self::Rounds => "stopped: the driver's round backstop was reached",
        }
    }
}

/// What filing a stopped run did: its INCOMPLETE record and its round link, apart.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Unfinished {
    /// The lines of what did not land of the record; `None` when nothing was to be filed: the run
    /// files no telemetry, its segment's record was attempted already (the binary filed the run's
    /// end itself), or its segment is one a resume set a stopped part aside for and that took no
    /// step ([`set_aside`]).
    pub record: Option<Vec<String>>,
    /// Why the round link of what the run has could not be left, so the branch's next round
    /// building on an older one is said (realm @nick/craft, node #982); `None` when it was left or
    /// there is none to leave.
    pub unlinked: Option<String>,
}

/// Files the INCOMPLETE record of the run in `run`, its `notRun` lines saying why it stopped, and
/// its round link, so the branch's next round builds on this one, telemetry or not.
pub fn unfinished_apart(run: &Path, not_run: &[&str], w: &dyn Writer) -> Unfinished {
    let unlinked = crate::rereview::interrupted::file_saved(run);
    Unfinished {
        record: record_stop(run, not_run, w),
        unlinked,
    }
}

/// [`unfinished_apart`] for a driver that only notes what did not land: the record's lines and the
/// round link's; `None` when nothing was to be filed and nothing failed.
pub fn unfinished(run: &Path, not_run: &[&str], w: &dyn Writer) -> Option<Vec<String>> {
    let Unfinished { record, unlinked } = unfinished_apart(run, not_run, w);
    match (record, unlinked) {
        (Some(mut lost), unlinked) => {
            lost.extend(unlinked);
            Some(lost)
        }
        (None, unlinked) => unlinked.map(|line| vec![line]),
    }
}

/// The INCOMPLETE record of [`unfinished`], `None` when there is none to file.
fn record_stop(run: &Path, not_run: &[&str], w: &dyn Writer) -> Option<Vec<String>> {
    let mut filing = load(run)?;
    if filing.finished.is_some() || filing.record != Record::None {
        return None;
    }
    if set_aside(run, &filing) {
        return file_aside(run, &mut filing, w);
    }
    Some(file_stop(run, &mut filing, not_run, w).lost)
}

/// Whether the segment `filing` keeps in `run` is one a resume opened by setting the run's
/// stopped part aside, and the run has not moved since: the segment took no step and the run's
/// state still names it (`RunState::aside`), which the save committing any step that moves the run
/// clears — an accepted resume whose own telemetry save was lost among them. A resume refused from
/// it changes nothing in the run, which stands stopped as it was: the part it set aside, filed
/// again until it lands, is that stop's one INCOMPLETE record, and this segment files none of its
/// own, so retro counts the run once (realm @nick/craft, nodes #883, #875).
pub(super) fn set_aside(run: &Path, filing: &Filing) -> bool {
    filing.steps.is_empty()
        && !filing.segment.is_empty()
        && match crate::state::load(run) {
            Ok(s) => s.aside == filing.segment,
            Err(e) => never_moved(&e),
        }
}

/// Whether a state that would not load is one this binary never writes nor moves on, whenever it
/// is read: an earlier format's, a state gone or one it cannot parse — a resume refuses that run,
/// so the segment it opened stands for the stop it set aside. A newer format's run is that
/// craft's, and a read that failed otherwise may pass the next time: neither stands still.
fn never_moved(e: &crate::state::StateError) -> bool {
    use crate::state::StateError;
    match e {
        StateError::Version { found, .. } => *found < crate::state::STATE_VERSION,
        StateError::Unreadable { source, .. } => source.kind() == std::io::ErrorKind::NotFound,
        StateError::Malformed { .. } | StateError::NoDirty { .. } => true,
        StateError::Encode(_) | StateError::Unwritable { .. } => false,
    }
}

/// Marks the run's state in `run` as standing in `segment`, the one a resume is to open by setting
/// its stopped part aside ([`set_aside`]): `Ok` when it is marked, or its state is one this binary
/// never moves ([`never_moved`]), which [`set_aside`] reads as standing still; why when the state
/// cannot be read now or the mark cannot be written,
/// so the resume sets nothing aside rather than opening a segment its stop would file apart.
pub(super) fn mark_aside(run: &Path, segment: &str) -> Result<(), String> {
    let mut state = match crate::state::load(run) {
        Ok(s) => s,
        Err(e) if never_moved(&e) => return Ok(()),
        Err(e) => return Err(e.to_string()),
    };
    segment.clone_into(&mut state.aside);
    crate::state::save(run, &state).map_err(|e| e.to_string())
}

/// The stop a resume set aside, filed again now when it still waits — the stop's one record, so
/// a stop of the segment that set it aside has it on this pass: what did not land; `None` when
/// nothing waits, it landed already.
pub(super) fn file_aside(run: &Path, filing: &mut Filing, w: &dyn Writer) -> Option<Vec<String>> {
    if filing.pending.is_empty() {
        return None;
    }
    let mut lost = Vec::new();
    super::resume::file_pending(run, filing, &mut lost, w);
    keep(run, filing, &mut lost);
    Some(lost)
}

/// Why a stop [`set_aside`] covers files no record of its own, as a driver is told it.
pub const SET_ASIDE: &str = "a resume set this stop's stopped part aside, and that part's record is the stop's one record, filed again by a resume until it lands";

/// Whether the run in `run` stands in a segment [`set_aside`] says files no stop of its own, its
/// record not attempted: what a driver is told when [`unfinished`] files nothing for it.
#[must_use]
pub fn stands_aside(run: &Path) -> bool {
    load(run)
        .is_some_and(|f| f.finished.is_none() && f.record == Record::None && set_aside(run, &f))
}

/// What one attempt at a stopped segment's record did.
pub(super) struct Stopped {
    /// The lines of what did not land.
    pub(super) lost: Vec<String>,
    /// The store found the record its identity names filed already: an earlier attempt landed.
    pub(super) found: bool,
}

/// One attempt at the INCOMPLETE record of the stopped segment `filing` keeps — a retry when one
/// was made before —, kept with what it did. The record files under the identity of this stop
/// ([`stop_identity`]), derived the same at every attempt, so a retry the store answers by its
/// index, not only by the content's proof, which lives an hour: a late retry of a record that
/// landed files no second one, even when the save that counted its first attempt was lost.
pub(super) fn file_stop(
    run: &Path,
    filing: &mut Filing,
    not_run: &[&str],
    w: &dyn Writer,
) -> Stopped {
    if let Some(identity) = stop_identity(run, filing) {
        filing.identity = identity;
    }
    let identity = filing.identity.clone();
    let mut step = json!({
        "run": run.display().to_string(), "done": true,
        "report": run.join("report.md").display().to_string(),
        "verdict": "INCOMPLETE", "line": "", "notRun": not_run, "findings": [],
        "repo": filing.ctx.repo,
    });
    // What the state holds of where the run stood; a state that cannot be read leaves the record
    // a first review's, as before.
    if let Ok(state) = crate::state::load(run) {
        crate::finished::name_chain(&mut step, &state);
    }
    filing.stop = Some(step.clone());
    let mut lost = Vec::new();
    let found = file_record(run, filing, (&step, &identity), &mut lost, w);
    keep(run, filing, &mut lost);
    Stopped { lost, found }
}

/// The identity of the stop of the run in `run` this segment's record files: the segment's own,
/// kept from its opening ([`Filing::segment`]; for one opened before segments were named, the run's
/// directory, as a run that kept no identity is named), and how far it went — the steps it kept —,
/// so every attempt at one stop, in any process, names it alike, a segment that moved on past a stop
/// names its next one apart, and another segment's stop, after a resume that moved nothing, files
/// its own record. `None` for a stop attempted in a segment no segment names, by an earlier build:
/// it is sent again under what that attempt kept — the identity that build named it by, so the
/// store finds a first attempt that landed by its index, or, from before stops were named, none, so
/// the store matches it to that attempt by the content's proof.
fn stop_identity(run: &Path, filing: &Filing) -> Option<String> {
    if filing.segment.is_empty() && filing.attempts > 0 {
        return None;
    }
    let segment = craft_store::identity::run_identity(&filing.segment, run);
    let steps = filing.steps.len().to_string();
    Some(craft_store::identity::stop_identity(
        &segment,
        steps.as_bytes(),
    ))
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use serde_json::Value;

    use super::super::{Call, Ctx, StoreWriter, WriteError, open};
    use super::*;

    /// Keeps each call and answers it landed.
    #[derive(Default)]
    struct Kept(RefCell<Vec<(String, Value)>>);

    impl Writer for Kept {
        fn write(&self, call: &Call<'_>) -> Result<Value, WriteError> {
            self.0
                .borrow_mut()
                .push((call.command.to_owned(), call.request.clone()));
            Ok(json!({"ok": true, "reason": "", "file": "/store/r.json", "runDir": "/store/d"}))
        }
    }

    fn ctx() -> Ctx {
        Ctx {
            repo: "/r".into(),
            root: Some("/plugin".into()),
            craft_version: "0.50.0".into(),
            ..Ctx::default()
        }
    }

    #[test]
    fn a_stopped_run_is_filed_incomplete_once_with_why() {
        let run = tempfile::tempdir().unwrap();
        let w = Kept::default();
        let step = json!({"run": "/run", "done": false, "tasks": [], "phase": "scout"});
        open(run.path(), ctx(), "", &step, &w);
        assert_eq!(
            unfinished(run.path(), &["pi is not logged in"], &w),
            Some(vec![])
        );
        let calls = w.0.borrow();
        let (command, request) = calls.last().unwrap();
        assert_eq!(command, "finalize");
        assert_eq!(request["step"]["verdict"], json!("INCOMPLETE"));
        assert_eq!(request["step"]["notRun"], json!(["pi is not logged in"]));
        assert_eq!(request["step"]["repo"], json!("/r"));
        drop(calls);
        assert_eq!(unfinished(run.path(), &["again"], &w), None);
    }

    #[test]
    fn a_stopped_run_names_the_round_scope_and_base_its_state_holds() {
        let run = tempfile::tempdir().unwrap();
        let state: crate::state::RunState = serde_json::from_value(json!({
            "version": crate::state::STATE_VERSION,
            "context": {"repo": "/r", "base": "b264e96a", "spec": "", "craftRoot": null, "craftVersion": null},
            "diff": {"base": "b264e96a", "mergeBase": "m", "head": "h", "dirty": false, "files": [], "stat": "", "log": ""},
            "tracks": [], "light": false, "delta": true, "phase": "lenses", "tasks": [],
            "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
            "findings": [], "settled": [], "notes": [], "notRun": [],
            "chain": {"round": 2, "base": "ba2804eb"}
        }))
        .unwrap();
        crate::state::save(run.path(), &state).unwrap();
        let w = Kept::default();
        let step = json!({"run": "/run", "done": false, "tasks": [], "phase": "lenses"});
        open(run.path(), ctx(), "", &step, &w);
        unfinished(run.path(), &["stopped"], &w);
        let calls = w.0.borrow();
        let asked = &calls.last().unwrap().1["step"];
        assert_eq!(
            (
                &asked["round"],
                &asked["lensScope"],
                &asked["base"],
                &asked["head"]
            ),
            (&json!(2), &json!("delta"), &json!("ba2804eb"), &json!("h")),
            "the record of a stopped round 2 says round 2, not a first full review"
        );
    }

    #[test]
    fn a_run_that_files_no_telemetry_is_left_alone() {
        let run = tempfile::tempdir().unwrap();
        assert_eq!(
            unfinished(run.path(), &["why"], &StoreWriter::default()),
            None
        );
    }

    /// The lines are the ones the Claude Code driver files too (realm @nick/craft, node #638).
    #[test]
    fn the_cause_lines_are_the_parity_files() {
        let parity: Value = serde_json::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../content/parity/stop-causes.json"
        )))
        .unwrap();
        assert_eq!(parity["unfinished"], json!(UNFINISHED));
        for (key, cause) in [
            ("start", StopCause::Start),
            ("limit", StopCause::Limit),
            ("rate", StopCause::Rate),
            ("harness", StopCause::Harness),
            ("host", StopCause::Host),
            ("step", StopCause::Step),
            ("rounds", StopCause::Rounds),
        ] {
            assert_eq!(parity["causes"][key], json!(cause.note()), "{key}");
        }
    }

    /// The rate's line is the pace's give-up as the native drivers name it, never the usage
    /// limit's (realm @nick/craft, node #921).
    #[test]
    fn the_rate_line_is_the_pace_give_up() {
        assert_eq!(
            StopCause::Rate.note(),
            format!("stopped: {}", craft_step::stop::RATE_GIVE_UP)
        );
    }
}
