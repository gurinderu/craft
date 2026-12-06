//! A round set aside with no lock on the run — its submit found another process holding it —
//! reaches the next step that takes observations under the lock: its notes kept, its deadlines
//! abandoned, as its own submit would have; and the files are gone once the run holds them.

use serde_json::json;

use super::super::{memo, noted, observed, set_aside, submitted};
use super::{MISSING, RUST, note_now, obs, submit_now};
use crate::take;

/// The rounds' files set aside in `dir`, observations and notes.
fn asides(dir: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.contains(".aside-") || n.contains(".taken-"))
        .collect();
    names.sort();
    names
}

fn cut() -> serde_json::Value {
    json!([
        {"id": "a", "on": "named", "agent": RUST, "got": "threw", "said": MISSING},
        {"id": "a", "on": "default", "agent": RUST, "got": "answered"},
        {"id": "z", "on": "default", "got": "deadline"},
    ])
}

#[test]
fn a_round_set_aside_reaches_the_resume_s_notes_and_abandons_its_deadlines() {
    let d = tempfile::tempdir().unwrap();
    let wrote = set_aside(d.path(), Some(&obs(2, cut())), &["said by the host".into()]).unwrap();
    assert_eq!(wrote.len(), 2, "{wrote:?}");
    assert!(wrote.iter().all(|p| p.exists()));
    assert!(
        !observed::file(d.path()).exists(),
        "the run's own file untouched"
    );
    assert!(noted::left(d.path()).is_some_and(|l| wrote.contains(&l)));
    let taken = submit_now(d.path(), None, true).unwrap();
    assert_eq!(taken.abandoned, ["z"], "{taken:?}");
    let kept = noted::kept(d.path()).unwrap();
    assert!(
        kept.iter()
            .any(|n| n.starts_with("round 2: 1 task(s) on `craft:rust-reviewer`")),
        "{kept:?}"
    );
    assert!(kept.contains(&"said by the host".to_owned()), "{kept:?}");
    assert!(
        memo::load(d.path()).retired.is_empty(),
        "an earlier session's round retires nothing in the resume"
    );
    assert_eq!(
        observed::kept(d.path()).len(),
        1,
        "held by the run's file now"
    );
    assert_eq!(
        asides(d.path())
            .iter()
            .filter(|n| n.starts_with("host-observed"))
            .count(),
        0,
        "the observations' file taken and forgotten"
    );
    noted::forget(d.path());
    submitted(d.path());
    assert!(asides(d.path()).is_empty(), "{:?}", asides(d.path()));
    assert_eq!(noted::left(d.path()), None);
}

#[test]
fn a_note_step_takes_a_round_set_aside_and_a_later_one_waits() {
    let d = tempfile::tempdir().unwrap();
    set_aside(d.path(), Some(&obs(1, cut())), &[]).unwrap();
    let held = note_now(d.path(), None, &[], &[]).unwrap();
    assert_eq!(held.len(), 1, "{held:?}");
    assert_eq!(observed::kept(d.path())[0].round, 1);
    assert!(asides(d.path()).is_empty(), "{:?}", asides(d.path()));
    // One set aside after the note step took its files waits for the next step.
    set_aside(d.path(), Some(&obs(2, cut())), &[]).unwrap();
    assert_eq!(asides(d.path()).len(), 1);
    let taken = submit_now(d.path(), None, false).unwrap();
    assert_eq!(taken.abandoned, ["z"]);
    assert_eq!(observed::kept(d.path()).len(), 2);
    assert!(asides(d.path()).is_empty());
}

#[test]
fn nothing_observed_sets_nothing_aside_and_unreadable_observations_set_a_note_aside() {
    let d = tempfile::tempdir().unwrap();
    assert!(set_aside(d.path(), None, &[]).unwrap().is_empty());
    assert!(
        set_aside(d.path(), Some(&obs(1, json!([]))), &[])
            .unwrap()
            .is_empty()
    );
    assert!(asides(d.path()).is_empty());
    let wrote = set_aside(d.path(), Some("{not json"), &["said by the host".into()]).unwrap();
    assert_eq!(wrote.len(), 1, "one notes file, no observations: {wrote:?}");
    assert!(
        wrote[0].to_string_lossy().contains("host-degraded.aside-"),
        "{wrote:?}"
    );
    noted::snapshot(d.path());
    let kept = noted::kept(d.path()).unwrap();
    assert_eq!(kept.len(), 2, "{kept:?}");
    assert!(
        kept[0].starts_with(
            "the observations the driver sent of this round's tasks could not be read ("
        ),
        "{kept:?}"
    );
    assert_eq!(kept[1], "said by the host");
}

/// A round set aside that no driver's submit takes — the native driver resumed the run — still
/// gives its notes to the step that takes the run's answers, and is gone once that step forgets.
#[test]
fn a_round_set_aside_gives_its_notes_to_a_step_that_takes_no_observations() {
    let d = tempfile::tempdir().unwrap();
    set_aside(d.path(), Some(&obs(4, cut())), &[]).unwrap();
    noted::snapshot(d.path());
    let mut all = Vec::new();
    take::note(&mut all, &noted::kept(d.path()).unwrap());
    assert!(
        all.iter()
            .any(|n| n.starts_with("round 4: 1 task(s) on `craft:rust-reviewer`")),
        "{all:?}"
    );
    assert_eq!(
        noted::kept(d.path()).unwrap(),
        all,
        "taken again until forgotten"
    );
    noted::forget(d.path());
    assert!(asides(d.path()).is_empty(), "{:?}", asides(d.path()));
    assert!(noted::kept(d.path()).unwrap().is_empty());
}

/// A round set aside after a step's snapshot — landing while the step runs — is neither read nor
/// forgotten by that step, its kind's read of the notes included: the next step folds it whole,
/// its deadlines abandoned and its notes kept, as its own submit would have.
#[test]
fn a_round_set_aside_mid_step_waits_whole_for_the_next_step() {
    let d = tempfile::tempdir().unwrap();
    set_aside(d.path(), Some(&obs(1, cut())), &[]).unwrap();
    let first = submit_now(d.path(), None, true).unwrap();
    assert_eq!(first.abandoned, ["z"]);
    let late = json!([
        {"id": "y", "on": "named", "agent": RUST, "got": "threw", "said": MISSING},
        {"id": "y", "on": "default", "agent": RUST, "got": "deadline"},
    ]);
    set_aside(d.path(), Some(&obs(2, late)), &[]).unwrap();
    // The kind's step reads the notes and forgets them: the late round is no part of it.
    let read = noted::kept(d.path()).unwrap();
    assert!(!read.iter().any(|n| n.starts_with("round 2:")), "{read:?}");
    noted::forget(d.path());
    submitted(d.path());
    assert_eq!(asides(d.path()).len(), 1, "the late round waits");
    let next = submit_now(d.path(), None, true).unwrap();
    assert_eq!(next.abandoned, ["y"], "its deadline abandoned");
    let kept = noted::kept(d.path()).unwrap();
    assert!(kept.iter().any(|n| n.starts_with("round 2:")), "{kept:?}");
    assert!(asides(d.path()).is_empty(), "{:?}", asides(d.path()));
}

/// Observations set aside that cannot be read are kept, never forgotten, and named in a note by
/// every step that takes them, so the run never reads as a full one: the file gets its set-aside
/// name back as its read fails, and the next step's snapshot takes it again.
#[test]
fn unreadable_observations_set_aside_are_kept_and_named_in_a_note() {
    let d = tempfile::tempdir().unwrap();
    let broken = d.path().join("host-observed.aside-0-0-0.json");
    std::fs::write(&broken, "{not json").unwrap();
    submit_now(d.path(), None, true).unwrap();
    assert!(
        broken.exists(),
        "kept, set aside again: {:?}",
        asides(d.path())
    );
    let named = format!(
        "the observations of a round set aside in {} could not be read (",
        broken.display()
    );
    let kept = noted::kept(d.path()).unwrap();
    assert_eq!(
        kept.iter().filter(|n| n.starts_with(&named)).count(),
        1,
        "{kept:?}"
    );
    noted::forget(d.path());
    submitted(d.path());
    assert!(broken.exists(), "still kept after the step forgot");
    noted::snapshot(d.path());
    assert!(
        noted::kept(d.path())
            .unwrap()
            .iter()
            .any(|n| n.starts_with(&named)),
        "said again by the next step"
    );
}

/// A note step over observations set aside that cannot be read names the file in its answer, as
/// the step that takes the run's answers would.
#[test]
fn a_note_step_over_unreadable_observations_set_aside_names_them() {
    let d = tempfile::tempdir().unwrap();
    let broken = d.path().join("host-observed.aside-0-0-0.json");
    std::fs::write(&broken, "{not json").unwrap();
    let held = note_now(d.path(), None, &[], &[]).unwrap();
    let named = format!(
        "the observations of a round set aside in {} could not be read (",
        broken.display()
    );
    assert!(held.iter().any(|n| n.starts_with(&named)), "{held:?}");
    assert!(broken.exists(), "kept for the next step");
}

/// A file the step could not read as it took it, readable by the time the step forgets, is not
/// forgotten unread: whether it is forgotten was decided as it was read, and the next step takes
/// it, its round folded in whole.
#[test]
fn a_file_unreadable_as_taken_and_readable_at_the_forget_waits_for_the_next_step() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("host-observed.aside-0-0-0.json"), "{not").unwrap();
    noted::snapshot(d.path());
    let t = observed::taken(d.path(), Vec::new()).unwrap();
    assert!(!t.any && t.unread.len() == 1, "{:?}", t.unread);
    // The passing failure clears: the file reads now, wherever it is.
    let names = asides(d.path());
    assert_eq!(names.len(), 1, "{names:?}");
    std::fs::write(d.path().join(&names[0]), obs(3, cut())).unwrap();
    observed::forget_taken(d.path());
    assert_eq!(asides(d.path()).len(), 1, "not forgotten unread");
    let next = submit_now(d.path(), None, true).unwrap();
    assert_eq!(next.abandoned, ["z"], "its round folded in");
    assert!(asides(d.path()).is_empty(), "{:?}", asides(d.path()));
}

/// Notes set aside that cannot be read are kept and named, as observations are: never forgotten
/// unread, taken again by the next step.
#[test]
fn unreadable_notes_set_aside_are_kept_and_named_until_they_read() {
    let d = tempfile::tempdir().unwrap();
    let broken = d.path().join("host-degraded.aside-0-0-0.json");
    std::fs::write(&broken, "{not json").unwrap();
    noted::snapshot(d.path());
    let kept = noted::kept(d.path()).unwrap();
    let named = format!(
        "the degraded notes the host kept in {} could not be read (",
        broken.display()
    );
    assert!(
        kept.iter()
            .any(|n| n.starts_with(&named) && n.contains("at line 1 column")),
        "the parser's own words: {kept:?}"
    );
    noted::forget(d.path());
    assert!(broken.exists(), "kept after the step forgot");
    std::fs::write(&broken, "[\"read at last\"]").unwrap();
    noted::snapshot(d.path());
    assert_eq!(noted::kept(d.path()).unwrap(), ["read at last"]);
    noted::forget(d.path());
    assert!(asides(d.path()).is_empty(), "{:?}", asides(d.path()));
}

/// The run's directory made read-only until dropped, so no file in it can be renamed.
struct ReadOnly<'a>(&'a std::path::Path);

impl<'a> ReadOnly<'a> {
    fn new(dir: &'a std::path::Path) -> Self {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o555)).unwrap();
        Self(dir)
    }
}

impl Drop for ReadOnly<'_> {
    fn drop(&mut self) {
        use std::os::unix::fs::PermissionsExt;
        let _back = std::fs::set_permissions(self.0, std::fs::Permissions::from_mode(0o755));
    }
}

/// A file set aside that cannot be read, nor given its set-aside name back, fails the step before
/// any forget: it stays taken, and the next step reads it again — never deleted unread.
#[test]
fn an_unread_file_that_cannot_be_renamed_back_fails_the_step_and_is_read_again() {
    let d = tempfile::tempdir().unwrap();
    let notes = d.path().join("host-degraded.aside-0-0-0.json");
    let rounds = d.path().join("host-observed.aside-0-0-1.json");
    std::fs::write(&notes, "{not json").unwrap();
    std::fs::write(&rounds, "{not json").unwrap();
    noted::snapshot(d.path());
    let taken = |stem: &str| {
        d.path().join(format!(
            "{stem}.taken-0-0-{}.json",
            u8::from(stem == "host-observed")
        ))
    };
    {
        let _shut = ReadOnly::new(d.path());
        assert!(noted::kept(d.path()).is_err(), "the notes' step fails");
        assert!(
            observed::taken(d.path(), Vec::new()).is_err(),
            "the observations' step fails"
        );
    }
    for stem in ["host-degraded", "host-observed"] {
        assert!(
            taken(stem).exists(),
            "{stem}: still taken: {:?}",
            asides(d.path())
        );
    }
    // Readable by the next step, which takes them.
    std::fs::write(taken("host-degraded"), "[\"read at last\"]").unwrap();
    std::fs::write(taken("host-observed"), obs(6, cut())).unwrap();
    let next = submit_now(d.path(), None, true).unwrap();
    assert_eq!(next.abandoned, ["z"], "the round folded in");
    assert!(
        noted::kept(d.path())
            .unwrap()
            .contains(&"read at last".to_owned())
    );
    noted::forget(d.path());
    assert!(asides(d.path()).is_empty(), "{:?}", asides(d.path()));
}

/// A round set aside — another session's of the same number perhaps — only adds: a task the run
/// answered keeps its answer over the aside's timeout, and the round it counts as submitted is its
/// own, so its later notes are kept.
#[test]
fn a_round_set_aside_never_replaces_what_the_run_holds_nor_moves_the_submitted_round() {
    let d = tempfile::tempdir().unwrap();
    let timed_out = json!([{"id": "a", "on": "default", "agent": RUST, "got": "deadline"}]);
    set_aside(d.path(), Some(&obs(2, timed_out)), &[]).unwrap();
    let later = json!([{"id": "b", "on": "default", "agent": RUST, "got": "answered"}]);
    set_aside(d.path(), Some(&obs(5, later)), &[]).unwrap();
    let answered = json!([
        {"id": "a", "on": "named", "agent": RUST, "got": "threw", "said": MISSING},
        {"id": "a", "on": "default", "agent": RUST, "got": "answered"},
    ]);
    let taken = submit_now(d.path(), Some(&obs(2, answered)), false).unwrap();
    assert!(taken.abandoned.is_empty(), "the answer stands: {taken:?}");
    assert_eq!(
        memo::load(d.path()).submitted_round,
        Some(2),
        "its own round"
    );
    let third = json!([{"id": "c", "on": "named", "agent": RUST, "got": "empty"}, {"id": "c", "on": "default", "agent": RUST}]);
    let held = note_now(d.path(), Some(&obs(3, third)), &[], &[]).unwrap();
    assert!(
        held.iter().any(|n| n.starts_with("round 3:")),
        "kept, not late: {held:?}"
    );
}

/// Files set aside are read in the order they were written, whatever their names say.
#[test]
fn files_set_aside_are_read_in_the_order_they_were_written() {
    let d = tempfile::tempdir().unwrap();
    let at = |name: &str, note: &str, secs: u64| {
        let path = d.path().join(name);
        std::fs::write(&path, format!("[\"{note}\"]")).unwrap();
        let when = std::time::UNIX_EPOCH + std::time::Duration::from_secs(secs);
        std::fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(when)
            .unwrap();
    };
    at("host-degraded.aside-9-0-0.json", "written first", 1_000);
    at("host-degraded.aside-1-0-0.json", "written second", 2_000);
    noted::snapshot(d.path());
    assert_eq!(
        noted::kept(d.path()).unwrap(),
        ["written first", "written second"]
    );
}

/// One session: a note step kept round 2 as `a` falling back with no outcome yet; the busy submit's
/// whole round 2, the fallback's deadline included, was set aside; the resume's submit takes it as
/// that submit would have — `a` abandoned at its deadline, the set-aside outcome filling the held
/// run that had none.
#[test]
fn a_set_aside_outcome_fills_the_held_run_that_had_none_and_its_deadline_is_abandoned() {
    let d = tempfile::tempdir().unwrap();
    let begun = json!([
        {"id": "a", "on": "named", "agent": RUST, "got": "threw", "said": MISSING},
        {"id": "a", "on": "default", "agent": RUST},
    ]);
    note_now(d.path(), Some(&obs(2, begun)), &[], &[]).unwrap();
    let whole = json!([
        {"id": "a", "on": "named", "agent": RUST, "got": "threw", "said": MISSING},
        {"id": "a", "on": "default", "agent": RUST, "got": "deadline"},
    ]);
    set_aside(d.path(), Some(&obs(2, whole)), &[]).unwrap();
    let taken = submit_now(d.path(), None, true).unwrap();
    assert_eq!(taken.abandoned, ["a"], "{taken:?}");
    let round = &observed::kept(d.path())[0];
    let fallback: Vec<_> = round
        .tasks
        .iter()
        .filter(|e| e.on == observed::On::Default)
        .collect();
    assert_eq!(fallback.len(), 1, "one run on the default agent: {round:?}");
    assert_eq!(fallback[0].got, Some(observed::Got::Deadline));
}

/// A set-aside run on another agent than the held one — the fallback the run did not hold yet — is
/// added, and its notes said; a held run with an outcome keeps it over a set-aside deadline.
#[test]
fn a_set_aside_run_on_another_agent_is_added_and_a_held_answer_is_kept() {
    let d = tempfile::tempdir().unwrap();
    let held = json!([
        {"id": "a", "on": "named", "agent": RUST, "got": "threw", "said": MISSING},
        {"id": "b", "on": "named", "agent": RUST, "got": "answered"},
    ]);
    note_now(d.path(), Some(&obs(2, held)), &[], &[]).unwrap();
    let aside = json!([
        {"id": "a", "on": "default", "agent": RUST, "got": "answered"},
        {"id": "b", "on": "named", "agent": RUST, "got": "deadline"},
    ]);
    set_aside(d.path(), Some(&obs(2, aside)), &[]).unwrap();
    let taken = submit_now(d.path(), None, true).unwrap();
    assert!(taken.abandoned.is_empty(), "b's answer stands: {taken:?}");
    let round = &observed::kept(d.path())[0];
    let got = |id: &str, on: observed::On| {
        round
            .tasks
            .iter()
            .find(|e| e.id == id && e.on == on)
            .and_then(|e| e.got)
    };
    assert_eq!(
        got("a", observed::On::Default),
        Some(observed::Got::Answered),
        "{round:?}"
    );
    assert_eq!(
        got("b", observed::On::Named),
        Some(observed::Got::Answered),
        "{round:?}"
    );
    assert!(
        noted::kept(d.path())
            .unwrap()
            .iter()
            .any(|n| n.starts_with("round 2: 1 task(s) on `craft:rust-reviewer`")),
        "the fallback said"
    );
}

/// A note step folds the rounds set aside in after its own round and the run's kept one, by the
/// same rule: a held outcome stands, a held run with none takes the set-aside outcome, a run or a
/// round the run does not hold is added.
#[test]
fn a_note_step_adds_the_rounds_set_aside_after_its_own_and_the_kept_one() {
    let d = tempfile::tempdir().unwrap();
    let kept_round = json!([
        {"id": "a", "on": "named", "agent": RUST, "got": "threw", "said": MISSING},
        {"id": "a", "on": "default", "agent": RUST},
    ]);
    note_now(d.path(), Some(&obs(2, kept_round)), &[], &[]).unwrap();
    set_aside(
        d.path(),
        Some(&obs(
            2,
            json!([{"id": "a", "on": "default", "agent": RUST, "got": "deadline"}]),
        )),
        &[],
    )
    .unwrap();
    set_aside(
        d.path(),
        Some(&obs(
            3,
            json!([{"id": "c", "on": "default", "agent": RUST, "got": "deadline"}]),
        )),
        &[],
    )
    .unwrap();
    set_aside(
        d.path(),
        Some(&obs(
            4,
            json!([{"id": "e", "on": "default", "agent": RUST, "got": "answered"}]),
        )),
        &[],
    )
    .unwrap();
    let own = json!([
        {"id": "c", "on": "named", "agent": RUST, "got": "threw", "said": MISSING},
        {"id": "c", "on": "default", "agent": RUST, "got": "answered"},
    ]);
    note_now(d.path(), Some(&obs(3, own)), &[], &[]).unwrap();
    let rounds = observed::kept(d.path());
    let got = |round: u32, id: &str| {
        rounds
            .iter()
            .find(|r| r.round == round)
            .and_then(|r| {
                r.tasks
                    .iter()
                    .find(|e| e.id == id && e.on == observed::On::Default)
            })
            .and_then(|e| e.got)
    };
    assert_eq!(
        got(2, "a"),
        Some(observed::Got::Deadline),
        "filled: {rounds:?}"
    );
    assert_eq!(
        got(3, "c"),
        Some(observed::Got::Answered),
        "the note's own stands: {rounds:?}"
    );
    assert_eq!(
        got(4, "e"),
        Some(observed::Got::Answered),
        "added: {rounds:?}"
    );
    assert!(asides(d.path()).is_empty(), "{:?}", asides(d.path()));
}
