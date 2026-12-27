//! The plans a printed step carries, and the observations a note and a submit take, through the
//! run's files: notes kept in place of the ones they replace, a type retired for the next step's
//! plans, and only the submit's own deadlines abandoned.

use serde_json::{Value, json};

use super::{HostError, Taken, memo, noted, noting, observed, planned, submitted, submitting};

/// A note step, under the run's lock as the binary's note takes it.
fn note_now(
    dir: &std::path::Path,
    observed: Option<&str>,
    degraded: &[String],
    replaces: &[String],
) -> Result<Vec<String>, HostError> {
    let held = super::note_lock(dir)?;
    noting(&held, dir, observed, degraded, replaces)
}

/// A submit's taking of the observations, under the run's lock as the binary's submit holds it.
fn submit_now(
    dir: &std::path::Path,
    observed: Option<&str>,
    resume: bool,
) -> Result<Taken, HostError> {
    let held = super::lock::hold(dir)?;
    submitting(&held, dir, observed, resume)
}

const RUST: &str = "craft:rust-reviewer";
const MISSING: &str = "Error: Agent type 'craft:rust-reviewer' not found";

fn step(tasks: Value) -> Value {
    let mut s = json!({"run": "/r", "done": false});
    s["tasks"] = tasks;
    s
}

fn obs(round: u32, tasks: Value) -> String {
    let mut o = json!({"round": round});
    o["tasks"] = tasks;
    o.to_string()
}

#[test]
fn each_pending_task_gets_its_plan_and_a_retired_type_goes_to_the_default() {
    let d = tempfile::tempdir().unwrap();
    let typed = json!([{"id": "a", "kind": "lens", "model": "opus", "agentType": "rust-reviewer"}]);
    let mut s = step(typed.clone());
    assert_eq!(planned(d.path(), &mut s, true, Vec::new()), None);
    assert_eq!(s["tasks"][0]["plan"]["agent"], RUST);
    assert!(s.get("hostLog").is_none());
    assert!(memo::file(d.path()).exists(), "a fresh run writes its memo");
    memo::save(
        d.path(),
        &memo::Memo {
            retired: vec![RUST.into()],
            ..memo::Memo::default()
        },
    )
    .unwrap();
    let mut later = step(typed.clone());
    assert_eq!(
        planned(d.path(), &mut later, false, vec!["said".into()]),
        None
    );
    assert_eq!(later["tasks"][0]["plan"]["agent"], Value::Null);
    assert_eq!(later["tasks"][0]["plan"]["insteadOf"], RUST);
    assert_eq!(later["hostLog"], json!(["said"]));
    let mut fresh = step(typed);
    assert_eq!(planned(d.path(), &mut fresh, true, Vec::new()), None);
    assert_eq!(
        fresh["tasks"][0]["plan"]["agent"], RUST,
        "a start remembers no earlier use of the directory"
    );
    assert!(memo::load(d.path()).retired.is_empty());
}

#[test]
fn an_unshipped_agent_is_said_in_the_log_once_a_run() {
    let d = tempfile::tempdir().unwrap();
    let tasks = json!([{"id": "a", "agentType": "no-such"}, {"id": "b", "agentType": "no-such"}]);
    let mut s = step(tasks.clone());
    assert_eq!(planned(d.path(), &mut s, true, Vec::new()), None);
    assert_eq!(
        s["hostLog"],
        json!([
            "⚠️ task agent 'no-such' is not one this plugin ships — its tasks run on the default agent type"
        ])
    );
    let mut again = step(tasks.clone());
    assert_eq!(planned(d.path(), &mut again, false, Vec::new()), None);
    assert!(again.get("hostLog").is_none(), "{again}");
    // A later step that first meets the token remembers it as well as a start does.
    std::fs::remove_file(memo::file(d.path())).unwrap();
    assert_eq!(
        planned(d.path(), &mut step(tasks.clone()), false, Vec::new()),
        None
    );
    assert_eq!(memo::load(d.path()).unshipped, ["no-such"]);
    let mut third = step(tasks);
    assert_eq!(planned(d.path(), &mut third, false, Vec::new()), None);
    assert!(third.get("hostLog").is_none(), "{third}");
}

#[test]
fn a_note_said_again_replaces_the_one_its_earlier_observations_gave() {
    let d = tempfile::tempdir().unwrap();
    let first = json!([{"id": "a", "on": "named", "agent": RUST, "got": "empty"}, {"id": "a", "on": "default", "agent": RUST}]);
    let held = note_now(d.path(), Some(&obs(1, first)), &[], &[]).unwrap();
    assert_eq!(held.len(), 1, "{held:?}");
    assert!(held[0].starts_with("round 1: 1 task(s)"), "{held:?}");
    let second = json!([
        {"id": "a", "on": "named", "agent": RUST, "got": "empty"},
        {"id": "a", "on": "default", "agent": RUST, "got": "answered"},
        {"id": "b", "on": "named", "agent": RUST, "got": "empty"},
        {"id": "b", "on": "default", "agent": RUST},
    ]);
    let held = note_now(d.path(), Some(&obs(1, second)), &[], &[]).unwrap();
    assert_eq!(held.len(), 1, "the note it replaces is gone: {held:?}");
    assert!(held[0].starts_with("round 1: 2 task(s)"), "{held:?}");
    assert_eq!(observed::kept(d.path())[0].tasks.len(), 4);
}

#[test]
fn a_submit_keeps_the_rounds_notes_in_place_of_the_kept_ones_and_retires_the_missing_type() {
    let d = tempfile::tempdir().unwrap();
    let fell = json!([{"id": "a", "on": "named", "agent": RUST, "got": "threw", "said": MISSING}, {"id": "a", "on": "default", "agent": RUST}]);
    note_now(d.path(), Some(&obs(1, fell)), &[], &[]).unwrap();
    let whole = json!([
        {"id": "a", "on": "named", "agent": RUST, "got": "threw", "said": MISSING},
        {"id": "a", "on": "default", "agent": RUST, "got": "answered"},
        {"id": "b", "on": "named", "agent": RUST, "got": "empty"},
        {"id": "b", "on": "default", "agent": RUST, "got": "deadline"},
    ]);
    let Taken { abandoned, log } = submit_now(d.path(), Some(&obs(1, whole)), false).unwrap();
    assert_eq!(abandoned, ["b"]);
    assert_eq!(log.len(), 1, "{log:?}");
    let kept = noted::kept(d.path()).unwrap();
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert!(
        kept[0].starts_with("round 1: 2 task(s) on `craft:rust-reviewer`"),
        "{kept:?}"
    );
    assert!(
        kept[0].contains(&format!("(the first failed with \"{MISSING}\")")),
        "{kept:?}"
    );
    let m = memo::load(d.path());
    assert_eq!(m.retired, [RUST]);
    assert_eq!(
        m.last_failure.get(RUST).map(String::as_str),
        Some("returned nothing")
    );
    assert_eq!(m.submitted_round, Some(1));
    submitted(d.path());
    assert!(!observed::file(d.path()).exists());
}

#[test]
fn a_resumes_submit_takes_the_kept_round_abandons_its_deadlines_and_retires_nothing_of_it() {
    let d = tempfile::tempdir().unwrap();
    let cut = json!([
        {"id": "a", "on": "named", "agent": RUST, "got": "threw", "said": MISSING},
        {"id": "a", "on": "default", "agent": RUST},
        {"id": "z", "on": "default", "got": "deadline"},
    ]);
    let notes = note_now(d.path(), Some(&obs(3, cut)), &[], &[]).unwrap();
    let taken = submit_now(d.path(), None, true).unwrap();
    assert_eq!(taken.abandoned, ["z"], "{taken:?}");
    assert!(taken.log.is_empty(), "nothing retired to say: {taken:?}");
    assert_eq!(
        noted::kept(d.path()).unwrap(),
        notes,
        "the kept notes stand as they were"
    );
    let m = memo::load(d.path());
    assert!(
        m.retired.is_empty(),
        "the cut session's wording retires nothing in the one resuming: {m:?}"
    );
    assert_eq!(
        m.submitted_round, None,
        "the resuming session counts from one"
    );
}

#[test]
fn a_resume_tries_again_the_agents_another_session_retired_keeping_their_last_failure() {
    let d = tempfile::tempdir().unwrap();
    let mut was = memo::Memo {
        retired: vec![RUST.into()],
        submitted_round: Some(4),
        ..memo::Memo::default()
    };
    was.last_failure
        .insert(RUST.into(), "returned nothing".into());
    memo::save(d.path(), &was).unwrap();
    submit_now(d.path(), None, false).unwrap();
    assert_eq!(memo::load(d.path()).retired, [RUST], "a submit keeps them");
    submit_now(d.path(), None, true).unwrap();
    let m = memo::load(d.path());
    assert!(m.retired.is_empty(), "{m:?}");
    assert_eq!(m.last_failure, was.last_failure);
    let mut s = step(json!([{"id": "a", "kind": "lens", "agentType": "rust-reviewer"}]));
    assert_eq!(planned(d.path(), &mut s, false, Vec::new()), None);
    assert_eq!(s["tasks"][0]["plan"]["agent"], RUST);
    // What the resuming session itself sees retires the agent again.
    let fell = json!([{"id": "a", "on": "named", "agent": RUST, "got": "threw", "said": MISSING}, {"id": "a", "on": "default", "agent": RUST}]);
    let taken = submit_now(d.path(), Some(&obs(1, fell)), true).unwrap();
    assert_eq!(memo::load(d.path()).retired, [RUST]);
    assert_eq!(taken.log.len(), 1, "{taken:?}");
}

#[test]
fn a_resume_knows_its_own_agents_in_notes_kept_under_the_plugins_other_name() {
    let d = tempfile::tempdir().unwrap();
    let fell = |id: &str, agent: &str| {
        [
            json!({"id": id, "on": "named", "agent": agent, "got": "empty"}),
            json!({"id": id, "on": "default", "agent": agent, "got": "answered"}),
        ]
    };
    let kept = [
        fell("t", "craft-review:review-task"),
        fell("r", "craft-review:rust-reviewer"),
    ]
    .concat();
    let held = note_now(d.path(), Some(&obs(1, json!(kept))), &[], &[]).unwrap();
    let of_the_reviewer = "round 1: 1 task(s) on `craft-review:rust-reviewer` ran on the default agent type instead, without its rubric (the first returned nothing) — this run is weaker than a normal one, not broken.";
    assert_eq!(held, [of_the_reviewer], "the lean agent's is no such note");
    let taken = submit_now(d.path(), None, true).unwrap();
    assert_eq!(noted::kept(d.path()).unwrap(), [of_the_reviewer]);
    assert_eq!(taken.log.len(), 1, "{taken:?}");
    assert!(
        taken.log[0].contains("`craft-review:review-task`") && taken.log[0].contains("no weaker"),
        "{taken:?}"
    );
}

#[test]
fn the_deadlines_a_note_kept_are_abandoned_when_the_submits_own_cannot_be_read() {
    let d = tempfile::tempdir().unwrap();
    let late = json!([{"id": "z", "on": "named", "agent": RUST, "got": "deadline"}]);
    note_now(d.path(), Some(&obs(2, late)), &[], &[]).unwrap();
    let taken = submit_now(d.path(), Some("nope"), false).unwrap();
    assert_eq!(taken.abandoned, ["z"], "{taken:?}");
}

#[test]
fn a_note_of_a_round_already_submitted_is_not_kept_until_a_resume_starts_the_count_again() {
    let d = tempfile::tempdir().unwrap();
    let fell = json!([{"id": "a", "on": "named", "agent": RUST, "got": "empty"}, {"id": "a", "on": "default", "agent": RUST}]);
    submit_now(d.path(), Some(&obs(2, fell.clone())), false).unwrap();
    submitted(d.path());
    noted::forget(d.path());
    for round in [1, 2] {
        let held = note_now(d.path(), Some(&obs(round, fell.clone())), &[], &[]).unwrap();
        assert!(held.is_empty(), "round {round}: {held:?}");
        assert!(!observed::file(d.path()).exists(), "round {round}");
    }
    let held = note_now(d.path(), Some(&obs(3, fell.clone())), &[], &[]).unwrap();
    assert_eq!(held.len(), 1, "a later round is kept: {held:?}");
    submit_now(d.path(), None, true).unwrap();
    submitted(d.path());
    noted::forget(d.path());
    let held = note_now(d.path(), Some(&obs(1, fell)), &[], &[]).unwrap();
    assert_eq!(held.len(), 1, "the resuming session's round 1: {held:?}");
}

#[test]
fn a_note_whose_notes_cannot_be_written_keeps_none_of_its_observations() {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(noted::file(d.path())).unwrap();
    let fell = json!([{"id": "a", "on": "named", "agent": RUST, "got": "empty"}, {"id": "a", "on": "default", "agent": RUST}]);
    note_now(d.path(), Some(&obs(1, fell.clone())), &[], &[]).unwrap_err();
    assert!(!observed::file(d.path()).exists());
    std::fs::remove_dir(noted::file(d.path())).unwrap();
    let held = note_now(d.path(), Some(&obs(1, fell)), &[], &[]).unwrap();
    assert!(held[0].starts_with("round 1: 1 task(s)"), "{held:?}");
}

#[test]
fn notes_landing_together_keep_every_observation() {
    let d = tempfile::tempdir().unwrap();
    std::thread::scope(|s| {
        for t in 0..8 {
            let dir = d.path();
            s.spawn(move || {
                for i in 0..10 {
                    let id = format!("t{t}-{i}");
                    let seen = json!([{"id": id, "on": "named", "agent": RUST, "got": "empty"}, {"id": id, "on": "default", "agent": RUST}]);
                    note_now(dir, Some(&obs(1, seen)), &[], &[]).unwrap();
                }
            });
        }
    });
    let kept = observed::kept(d.path());
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].tasks.len(), 160, "no note's observations lost");
    let notes = noted::kept(d.path()).unwrap();
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].starts_with("round 1: 80 task(s)"), "{notes:?}");
    drop(super::lock::bounded(
        std::time::Duration::from_millis(50),
        || super::lock::hold(d.path()).unwrap(),
    ));
}

#[test]
fn a_submit_with_nothing_observed_writes_nothing() {
    let d = tempfile::tempdir().unwrap();
    assert_eq!(submit_now(d.path(), None, false).unwrap(), Taken::default());
    let left: Vec<_> = std::fs::read_dir(d.path())
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    assert_eq!(left, [super::lock::file(d.path())], "only the run's lock");
}

/// Observations the binary cannot read, each as the driver could send them: not JSON, not their
/// shape, an escape JSON allows but Rust's strings refuse (a lone surrogate, as a throw's text cut
/// inside a pair gives), and a line cut short.
const UNREADABLE: [&str; 5] = [
    "nope",
    r#"{"tasks": []}"#,
    r#"{"round": 1, "tasks": [{"id": "a", "on": "elsewhere"}]}"#,
    r#"{"round": 1, "tasks": [{"id": "a", "on": "named", "agent": "craft:rust-reviewer", "got": "threw", "said": "Error: \ud83d"}]}"#,
    r#"{"round": 1, "tasks": [{"id": "a", "on": "named""#,
];

#[test]
fn a_submit_with_observations_it_cannot_read_goes_on_and_says_the_run_may_be_weaker() {
    for bad in UNREADABLE {
        let d = tempfile::tempdir().unwrap();
        let taken = submit_now(d.path(), Some(bad), false).unwrap();
        assert!(taken.abandoned.is_empty(), "{bad}: {taken:?}");
        let kept = noted::kept(d.path()).unwrap();
        assert_eq!(kept.len(), 1, "{bad}: {kept:?}");
        assert!(
            kept[0].starts_with(
                "the observations the driver sent of this round's tasks could not be read ("
            ),
            "{bad}: {kept:?}"
        );
        assert!(
            kept[0].ends_with("): part of this run may have run weaker than it reads."),
            "{bad}: {kept:?}"
        );
        assert!(
            !observed::file(d.path()).exists(),
            "{bad}: nothing unread is kept"
        );
    }
}

#[test]
fn a_note_with_observations_it_cannot_read_gives_that_note_and_keeps_what_the_run_held() {
    let d = tempfile::tempdir().unwrap();
    let fell = json!([{"id": "a", "on": "named", "agent": RUST, "got": "empty"}, {"id": "a", "on": "default", "agent": RUST}]);
    let held = note_now(d.path(), Some(&obs(1, fell)), &[], &[]).unwrap();
    for bad in UNREADABLE {
        let notes = note_now(d.path(), Some(bad), &[], &[]).unwrap();
        assert!(
            notes.contains(&held[0]),
            "{bad}: the kept observations' notes stand: {notes:?}"
        );
        assert!(
            notes.last().unwrap().starts_with(
                "the observations the driver sent of this round's tasks could not be read ("
            ),
            "{bad}: {notes:?}"
        );
        assert_eq!(observed::kept(d.path()).len(), 1, "{bad}");
    }
}

#[test]
fn a_memo_that_cannot_be_saved_leaves_the_step_planned_and_says_so() {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(memo::file(d.path())).unwrap();
    let mut s = step(json!([{"id": "a", "kind": "lens", "model": "opus"}]));
    let unsaved = planned(d.path(), &mut s, true, vec!["said".into()]);
    let line = unsaved.unwrap();
    assert!(
        line.starts_with("⚠️ the run's launch-plan memo could not be saved in ")
            && line.contains("host-plan.json"),
        "{line}"
    );
    assert_eq!(s["tasks"][0]["plan"]["agent"], super::plan::TASK_AGENT);
    assert_eq!(s["hostLog"], json!(["said", line]));
}

#[test]
fn a_submit_whose_memo_cannot_be_saved_goes_on_and_says_so() {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(memo::file(d.path())).unwrap();
    let fell = json!([{"id": "a", "on": "named", "agent": RUST, "got": "threw", "said": MISSING}, {"id": "a", "on": "default", "agent": RUST, "got": "answered"}]);
    let taken = submit_now(d.path(), Some(&obs(1, fell)), false).unwrap();
    assert!(
        taken
            .log
            .last()
            .is_some_and(|l| l.starts_with("⚠️ the run's launch-plan memo could not be saved")),
        "{taken:?}"
    );
    assert_eq!(
        noted::kept(d.path()).unwrap().len(),
        1,
        "the round's note still kept"
    );
}

#[test]
fn a_note_waits_for_the_runs_lock_and_refuses_at_its_bound() {
    let d = tempfile::tempdir().unwrap();
    let held = super::lock::hold(d.path()).unwrap();
    let wait = std::time::Duration::from_millis(50);
    let fell = json!([{"id": "a", "on": "named", "agent": RUST, "got": "empty"}, {"id": "a", "on": "default", "agent": RUST}]);
    let note = super::lock::bounded(wait, || {
        note_now(d.path(), Some(&obs(1, fell.clone())), &[], &[])
    });
    let Err(refused @ HostError::SubmitHeld(_)) = note else {
        panic!("{note:?}");
    };
    let said = refused.to_string();
    assert!(
        said.starts_with("a submit held the run past this note's wait (")
            && said.contains("it carries the round's observations itself"),
        "{said}"
    );
    assert!(
        !observed::file(d.path()).exists(),
        "nothing written past the lock"
    );
    assert!(
        !noted::file(d.path()).exists(),
        "nothing written past the lock"
    );
    drop(held);
    note_now(d.path(), Some(&obs(1, fell)), &[], &[]).unwrap();
    assert!(observed::file(d.path()).exists());
}

/// Runs `step` while another thread holds the run's lock in `dir` and lets it go after
/// [`HOLD`]: what `step` returned, and how long it took.
fn once_let_go<T>(dir: &std::path::Path, step: impl FnOnce() -> T) -> (T, std::time::Duration) {
    let (held, taken) = std::sync::mpsc::channel();
    std::thread::scope(|s| {
        s.spawn(move || {
            let lock = super::lock::hold(dir).unwrap();
            held.send(()).unwrap();
            std::thread::sleep(HOLD);
            drop(lock);
        });
        taken.recv().unwrap();
        let began = std::time::Instant::now();
        let out = super::lock::bounded(std::time::Duration::from_secs(10), step);
        (out, began.elapsed())
    })
}

const HOLD: std::time::Duration = std::time::Duration::from_millis(200);

#[test]
fn a_note_waits_while_the_lock_is_held_and_goes_on_once_it_is_let_go() {
    let d = tempfile::tempdir().unwrap();
    let fell = json!([{"id": "a", "on": "named", "agent": RUST, "got": "empty"}, {"id": "a", "on": "default", "agent": RUST}]);
    let (note, took) = once_let_go(d.path(), || {
        note_now(d.path(), Some(&obs(1, fell.clone())), &[], &[])
    });
    assert_eq!(note.unwrap().len(), 1, "the note's notes kept");
    assert!(took >= HOLD / 2, "it waited for the holder: {took:?}");
    assert!(observed::file(d.path()).exists(), "its observations kept");
}

#[cfg(unix)]
#[test]
fn a_note_lock_that_fails_for_another_reason_is_not_said_as_a_submit() {
    use std::os::unix::fs::PermissionsExt;
    let d = tempfile::tempdir().unwrap();
    let run = d.path().join("run");
    std::fs::create_dir(&run).unwrap();
    std::fs::set_permissions(&run, std::fs::Permissions::from_mode(0o555)).unwrap();
    let refused = super::note_lock(&run);
    std::fs::set_permissions(&run, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(matches!(refused, Err(HostError::Handoff(_))), "{refused:?}");
}

#[path = "aside_tests.rs"]
mod aside;
