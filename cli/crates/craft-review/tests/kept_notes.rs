//! The degraded notes of a round its host ended without a submit — a stopping signal cut it short
//! — kept in the run's directory beside the answers that landed: the resume takes them, and the
//! finished review says it ran weaker (realm @nick/craft, node #752).

mod common;

use common::{fixture, lens, opts, small_run, write_answer};
use craft_review::Error;
use craft_review::state;
use craft_review::step::{self, Said, StepError};
use craft_step::noted;
use serde_json::{Value, json};

const NOTE: &str = "round 1: 3 task(s) named `consumer-x`, whose prompt body the Codex driver did not find, and ran on the bare task prompt — this run is weaker than a normal one, not broken.";

/// The round's answers written to their files, as its agents wrote them before the signal.
fn answers_landed(step: &Value) {
    for name in ["errors", "correctness", "intent", "tests"] {
        let id = format!("lens-rust-{name}-r1");
        write_answer(step, &id, &lens(name, &[]).to_string());
    }
}

#[test]
fn a_resume_takes_the_notes_kept_by_an_interrupted_round_into_the_finished_review() {
    let repo = fixture(true);
    let out = tempfile::tempdir().unwrap();
    let (run, s) = small_run(repo.path(), out.path());
    answers_landed(&s);
    noted::keep(&run, &[NOTE.to_owned()]).unwrap();
    let resume = Said {
        resume: true,
        ..Said::default()
    };
    let s = step::submit_with(&run, None, &resume).unwrap();
    assert_eq!(
        (s["verdict"].clone(), s["degraded"].clone()),
        (json!("Approve"), json!([NOTE])),
        "{s}"
    );
    let report = std::fs::read_to_string(state::report_path(&run)).unwrap();
    assert!(
        report.contains(&format!(
            "## Degraded\n\nThe host ran part of this review weaker than it asked:\n\n- {NOTE}\n"
        )),
        "{report}"
    );
    assert!(
        !noted::file(&run).exists(),
        "forgotten once the state holds them"
    );
}

#[test]
fn notes_kept_and_said_again_are_named_once() {
    let repo = fixture(true);
    let out = tempfile::tempdir().unwrap();
    let (run, s) = small_run(repo.path(), out.path());
    answers_landed(&s);
    noted::keep(&run, &[NOTE.to_owned()]).unwrap();
    let said = [NOTE.to_owned()];
    let s = step::submit_with(
        &run,
        None,
        &Said {
            degraded: &said,
            ..Said::default()
        },
    )
    .unwrap();
    assert_eq!(s["degraded"], json!([NOTE]), "{s}");
}

#[test]
fn a_run_with_no_kept_note_finishes_as_it_did() {
    let repo = fixture(true);
    let out = tempfile::tempdir().unwrap();
    let (run, s) = small_run(repo.path(), out.path());
    answers_landed(&s);
    let resume = Said {
        resume: true,
        ..Said::default()
    };
    let s = step::submit_with(&run, None, &resume).unwrap();
    assert_eq!(s["verdict"], json!("Approve"), "{s}");
    assert!(s.get("degraded").is_none(), "{s}");
    let report = std::fs::read_to_string(state::report_path(&run)).unwrap();
    assert!(!report.contains("## Degraded"), "{report}");
}

#[test]
fn a_submit_whose_state_could_not_be_saved_keeps_the_notes_for_the_next() {
    let repo = fixture(true);
    let out = tempfile::tempdir().unwrap();
    let (run, s) = small_run(repo.path(), out.path());
    answers_landed(&s);
    noted::keep(&run, &[NOTE.to_owned()]).unwrap();
    let resume = Said {
        resume: true,
        ..Said::default()
    };
    // The state's temporary file a directory: the save fails after the notes were read.
    let blocker = run.join("state.json.tmp");
    std::fs::create_dir(&blocker).unwrap();
    let failed = step::submit_with(&run, None, &resume);
    std::fs::remove_dir(&blocker).unwrap();
    assert!(failed.is_err(), "{failed:?}");
    assert_eq!(
        noted::kept(&run).unwrap(),
        [NOTE],
        "kept until a saved state holds them"
    );
    let s = step::submit_with(&run, None, &resume).unwrap();
    assert_eq!(s["degraded"], json!([NOTE]), "{s}");
    assert!(!noted::file(&run).exists());
}

#[test]
fn a_fresh_start_over_notes_a_host_kept_is_refused() {
    let repo = fixture(true);
    let out = tempfile::tempdir().unwrap();
    let run = out.path().join("run");
    std::fs::create_dir_all(&run).unwrap();
    noted::keep(&run, &[NOTE.to_owned()]).unwrap();
    let err = step::start(&opts(repo.path(), out.path())).unwrap_err();
    assert!(
        matches!(&err, Error::Step(StepError::Leftovers(f)) if *f == noted::file(&run)),
        "{err}"
    );
    assert!(!state::state_path(&run).exists());
    assert_eq!(noted::kept(&run).unwrap(), [NOTE], "left as it was");
}

/// Notes a host holding no lock set aside — the native driver whose submit found the run busy —
/// reach the finished review its resume takes the answers into, the report saying it ran weaker.
#[test]
fn a_resume_takes_the_notes_a_busy_round_set_aside_into_the_finished_review() {
    let repo = fixture(true);
    let out = tempfile::tempdir().unwrap();
    let (run, s) = small_run(repo.path(), out.path());
    answers_landed(&s);
    noted::set_aside(&run, &[NOTE.to_owned()]).unwrap();
    // The step that holds the run takes its snapshot of what is set aside as it begins.
    noted::snapshot(&run);
    let resume = Said {
        resume: true,
        ..Said::default()
    };
    let s = step::submit_with(&run, None, &resume).unwrap();
    assert_eq!(
        (s["verdict"].clone(), s["degraded"].clone()),
        (json!("Approve"), json!([NOTE])),
        "{s}"
    );
    assert_eq!(noted::left(&run), None, "taken and forgotten");
}

#[test]
fn a_fresh_start_over_notes_a_host_set_aside_is_refused() {
    let repo = fixture(true);
    let out = tempfile::tempdir().unwrap();
    let run = out.path().join("run");
    std::fs::create_dir_all(&run).unwrap();
    let aside = noted::set_aside(&run, &[NOTE.to_owned()]).unwrap().unwrap();
    let err = step::start(&opts(repo.path(), out.path())).unwrap_err();
    assert!(
        matches!(&err, Error::Step(StepError::Leftovers(f)) if *f == aside),
        "{err}"
    );
    assert!(!state::state_path(&run).exists());
}

/// Notes a step took of those set aside that cannot be read, nor given their set-aside name back,
/// fail the review's submit before it saves or forgets anything: the state stands as it was, the
/// file stays taken, and the next submit reads it — never deleted unread.
#[test]
fn a_submit_over_set_aside_notes_that_cannot_be_read_nor_renamed_back_saves_nothing() {
    let repo = fixture(true);
    let out = tempfile::tempdir().unwrap();
    let (run, s) = small_run(repo.path(), out.path());
    answers_landed(&s);
    noted::keep(&run, &[NOTE.to_owned()]).unwrap();
    let taken = run.join("host-degraded.taken-0-0-0.json");
    std::fs::write(&taken, "{not json").unwrap();
    // A directory that is not empty at its set-aside name: no file can be renamed over it.
    let back = run.join("host-degraded.aside-0-0-0.json");
    std::fs::create_dir_all(back.join("held")).unwrap();
    let state = std::fs::read(state::state_path(&run)).unwrap();
    let resume = Said {
        resume: true,
        ..Said::default()
    };
    let failed = step::submit_with(&run, None, &resume);
    assert!(failed.is_err(), "{failed:?}");
    assert_eq!(
        std::fs::read(state::state_path(&run)).unwrap(),
        state,
        "nothing saved"
    );
    assert!(taken.exists(), "still taken");
    assert!(noted::file(&run).exists(), "the kept notes not forgotten");
    std::fs::remove_dir_all(&back).unwrap();
    std::fs::write(&taken, "[\"read at last\"]").unwrap();
    let s = step::submit_with(&run, None, &resume).unwrap();
    assert_eq!(s["degraded"], json!([NOTE, "read at last"]), "{s}");
    assert_eq!(noted::left(&run), None, "taken and forgotten");
}

#[test]
fn a_stopped_review_resumed_without_given_answers_takes_kept_notes_and_forgets_them() {
    let repo = fixture(true);
    let out = tempfile::tempdir().unwrap();
    let (run, _) = small_run(repo.path(), out.path());
    let limit = Said {
        limit: Some("usage limit reached"),
        ..Said::default()
    };
    let stopped = step::submit_with(&run, None, &limit).unwrap();
    assert!(stopped["stopped"].is_object(), "{stopped}");
    noted::set_aside(&run, &[NOTE.to_owned()]).unwrap();
    noted::snapshot(&run);
    let resume = Said {
        resume: true,
        ..Said::default()
    };
    let again = step::submit_with(&run, None, &resume).unwrap();
    assert_eq!(again["done"], json!(false), "{again}");
    assert_eq!(state::load(&run).unwrap().degraded, [NOTE]);
    assert_eq!(noted::left(&run), None, "taken and forgotten");
}
