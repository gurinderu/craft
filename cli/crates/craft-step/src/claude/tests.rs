//! The plans a printed step carries, and the observations a note and a submit take, through the
//! run's files: notes kept in place of the ones they replace, a type retired for the next step's
//! plans, and only the submit's own deadlines abandoned.

use serde_json::{Value, json};

use super::{Taken, memo, noted, noting, observed, planned, submitted, submitting};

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
    let (notes, before) = noting(d.path(), &obs(1, first)).unwrap();
    assert!(before.is_empty());
    assert!(notes[0].starts_with("round 1: 1 task(s)"), "{notes:?}");
    let second = json!([
        {"id": "a", "on": "named", "agent": RUST, "got": "empty"},
        {"id": "a", "on": "default", "agent": RUST, "got": "answered"},
        {"id": "b", "on": "named", "agent": RUST, "got": "empty"},
        {"id": "b", "on": "default", "agent": RUST},
    ]);
    let (notes, before) = noting(d.path(), &obs(1, second)).unwrap();
    assert!(before[0].starts_with("round 1: 1 task(s)"), "{before:?}");
    assert!(notes[0].starts_with("round 1: 2 task(s)"), "{notes:?}");
    assert_eq!(observed::kept(d.path())[0].tasks.len(), 4);
}

#[test]
fn a_submit_keeps_the_rounds_notes_in_place_of_the_kept_ones_and_retires_the_missing_type() {
    let d = tempfile::tempdir().unwrap();
    let fell = json!([{"id": "a", "on": "named", "agent": RUST, "got": "threw", "said": MISSING}, {"id": "a", "on": "default", "agent": RUST}]);
    let (notes, before) = noting(d.path(), &obs(1, fell)).unwrap();
    noted::replace(d.path(), &notes, &before).unwrap();
    let whole = json!([
        {"id": "a", "on": "named", "agent": RUST, "got": "threw", "said": MISSING},
        {"id": "a", "on": "default", "agent": RUST, "got": "answered"},
        {"id": "b", "on": "named", "agent": RUST, "got": "empty"},
        {"id": "b", "on": "default", "agent": RUST, "got": "deadline"},
    ]);
    let Taken { abandoned, log } = submitting(d.path(), Some(&obs(1, whole))).unwrap();
    assert_eq!(abandoned, ["b"]);
    assert_eq!(log.len(), 1, "{log:?}");
    let kept = noted::kept(d.path());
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
    submitted(d.path());
    assert!(!observed::file(d.path()).exists());
}

#[test]
fn a_resumes_submit_takes_the_kept_round_but_abandons_none_of_its_deadlines() {
    let d = tempfile::tempdir().unwrap();
    let cut = json!([
        {"id": "a", "on": "named", "agent": RUST, "got": "threw", "said": MISSING},
        {"id": "a", "on": "default", "agent": RUST},
        {"id": "z", "on": "default", "got": "deadline"},
    ]);
    let (notes, before) = noting(d.path(), &obs(3, cut)).unwrap();
    noted::replace(d.path(), &notes, &before).unwrap();
    let taken = submitting(d.path(), None).unwrap();
    assert!(taken.abandoned.is_empty(), "{taken:?}");
    assert_eq!(
        noted::kept(d.path()),
        notes,
        "the kept notes stand as they were"
    );
    assert_eq!(
        memo::load(d.path()).retired,
        [RUST],
        "the cut round's wording retires the type"
    );
}

#[test]
fn a_submit_with_nothing_observed_writes_nothing() {
    let d = tempfile::tempdir().unwrap();
    assert_eq!(submitting(d.path(), None).unwrap(), Taken::default());
    assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 0);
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
        let taken = submitting(d.path(), Some(bad)).unwrap();
        assert!(taken.abandoned.is_empty(), "{bad}: {taken:?}");
        let kept = noted::kept(d.path());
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
    let (held, _) = noting(d.path(), &obs(1, fell)).unwrap();
    for bad in UNREADABLE {
        let (notes, before) = noting(d.path(), bad).unwrap();
        assert_eq!(before, held, "{bad}: the kept observations' notes stand");
        assert_eq!(notes.len(), 2, "{bad}: {notes:?}");
        assert_eq!(notes[0], held[0], "{bad}");
        assert!(
            notes[1].starts_with(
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
    let taken = submitting(d.path(), Some(&obs(1, fell))).unwrap();
    assert!(
        taken
            .log
            .last()
            .is_some_and(|l| l.starts_with("⚠️ the run's launch-plan memo could not be saved")),
        "{taken:?}"
    );
    assert_eq!(
        noted::kept(d.path()).len(),
        1,
        "the round's note still kept"
    );
}
