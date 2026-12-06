//! The notes a host keeps for the next submit: each once, nothing written for none, and an
//! unreadable file still read as a note.

use super::{file, forget, keep, kept, replace};

fn notes(ns: &[&str]) -> Vec<String> {
    ns.iter().map(|n| (*n).to_owned()).collect()
}

#[test]
fn notes_kept_over_two_rounds_are_read_back_each_once_in_order() {
    let d = tempfile::tempdir().unwrap();
    keep(d.path(), &notes(&["round 1: a", "round 1: b"])).unwrap();
    keep(d.path(), &notes(&[" round 1: a\n", "round 2: c", ""])).unwrap();
    assert_eq!(
        kept(d.path()).unwrap(),
        ["round 1: a", "round 1: b", "round 2: c"]
    );
    assert!(!d.path().join("host-degraded.json.tmp").exists());
}

#[test]
fn no_note_writes_no_file() {
    let d = tempfile::tempdir().unwrap();
    keep(d.path(), &[]).unwrap();
    keep(d.path(), &notes(&["  ", ""])).unwrap();
    assert!(!file(d.path()).exists());
    assert!(kept(d.path()).unwrap().is_empty());
}

#[test]
fn a_note_kept_already_leaves_the_file_as_it_was() {
    let d = tempfile::tempdir().unwrap();
    // Written compact, as `keep` never writes it: a rewrite would show.
    std::fs::write(file(d.path()), "[\"round 1: a\"]").unwrap();
    keep(d.path(), &notes(&["round 1: a"])).unwrap();
    assert_eq!(
        std::fs::read_to_string(file(d.path())).unwrap(),
        "[\"round 1: a\"]"
    );
}

#[test]
fn forgotten_notes_are_gone_and_forgetting_none_is_harmless() {
    let d = tempfile::tempdir().unwrap();
    forget(d.path());
    keep(d.path(), &notes(&["round 1: a"])).unwrap();
    forget(d.path());
    assert!(!file(d.path()).exists());
    assert!(kept(d.path()).unwrap().is_empty());
}

#[test]
fn an_unreadable_file_is_read_as_a_note_saying_so() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(file(d.path()), "{bad").unwrap();
    let read = kept(d.path()).unwrap();
    assert_eq!(read.len(), 1, "{read:?}");
    assert!(
        read[0].contains("host-degraded.json could not be read")
            && read[0].contains("weaker than it reads"),
        "{read:?}"
    );
    std::fs::remove_file(file(d.path())).unwrap();
    std::fs::create_dir(file(d.path())).unwrap();
    assert_eq!(
        kept(d.path()).unwrap().len(),
        1,
        "a directory in its place too"
    );
}

#[test]
fn a_file_that_cannot_be_written_is_an_error() {
    let d = tempfile::tempdir().unwrap();
    let gone = d.path().join("absent");
    assert!(keep(&gone, &notes(&["round 1: a"])).is_err());
}

#[test]
fn a_replaced_note_goes_and_the_others_stay_in_order() {
    let d = tempfile::tempdir().unwrap();
    keep(
        d.path(),
        &notes(&["kept by a cut round", "round 1: 1 task(s)"]),
    )
    .unwrap();
    let now = replace(
        d.path(),
        &notes(&["round 1: 2 task(s)"]),
        &notes(&[" round 1: 1 task(s)\n", "never kept"]),
    )
    .unwrap();
    assert_eq!(now, ["kept by a cut round", "round 1: 2 task(s)"]);
    assert_eq!(kept(d.path()).unwrap(), now);
}

#[test]
fn a_replace_that_changes_nothing_leaves_the_file_as_it_was() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(file(d.path()), "[\"round 1: a\"]").unwrap();
    let now = replace(d.path(), &notes(&["round 1: a"]), &notes(&["round 1: a"])).unwrap();
    assert_eq!(now, ["round 1: a"]);
    assert_eq!(
        std::fs::read_to_string(file(d.path())).unwrap(),
        "[\"round 1: a\"]"
    );
}

#[test]
fn replacing_every_note_with_none_removes_the_file() {
    let d = tempfile::tempdir().unwrap();
    keep(d.path(), &notes(&["round 1: a"])).unwrap();
    assert!(
        replace(d.path(), &[], &notes(&["round 1: a"]))
            .unwrap()
            .is_empty()
    );
    assert!(!file(d.path()).exists());
    assert!(
        replace(d.path(), &[], &[]).unwrap().is_empty(),
        "none to replace: nothing to remove"
    );
}

/// Notes set aside by a host holding no lock: taken by the step's one snapshot, forgotten once its
/// state holds them — and one set aside after that snapshot is neither read by that step nor
/// forgotten with it, for the next step to take.
#[test]
fn notes_set_aside_are_taken_once_and_survive_a_forget_of_what_was_taken_before_them() {
    let d = tempfile::tempdir().unwrap();
    keep(d.path(), &notes(&["kept"])).unwrap();
    assert_eq!(super::set_aside(d.path(), &notes(&["  "])).unwrap(), None);
    let first = super::set_aside(d.path(), &notes(&["aside 1", "kept"])).unwrap();
    assert!(first.is_some_and(|p| p.exists()));
    assert_eq!(super::left(d.path()), Some(file(d.path())));
    // The holder takes what is there; a round set aside meanwhile, then the holder forgets.
    super::snapshot(d.path());
    assert_eq!(kept(d.path()).unwrap(), ["kept", "aside 1"]);
    super::set_aside(d.path(), &notes(&["aside 2"])).unwrap();
    assert_eq!(
        kept(d.path()).unwrap(),
        ["kept", "aside 1"],
        "not read by this step"
    );
    forget(d.path());
    super::snapshot(d.path());
    assert_eq!(
        kept(d.path()).unwrap(),
        ["aside 2"],
        "the later one survived"
    );
    forget(d.path());
    super::snapshot(d.path());
    assert!(kept(d.path()).unwrap().is_empty());
    assert_eq!(super::left(d.path()), None);
    let names: Vec<_> = std::fs::read_dir(d.path()).unwrap().collect();
    assert!(names.is_empty(), "nothing left: {names:?}");
}

/// A step that took notes set aside and failed before its state held them takes them again.
#[test]
fn notes_taken_by_a_step_that_failed_are_taken_again() {
    let d = tempfile::tempdir().unwrap();
    super::set_aside(d.path(), &notes(&["aside"])).unwrap();
    assert!(
        kept(d.path()).unwrap().is_empty(),
        "read only once a step's snapshot took it"
    );
    super::snapshot(d.path());
    assert_eq!(kept(d.path()).unwrap(), ["aside"]);
    assert!(super::left(d.path()).is_some(), "taken, not yet forgotten");
    super::snapshot(d.path());
    assert_eq!(kept(d.path()).unwrap(), ["aside"], "taken again");
}

/// A note step's rewrite of the file leaves notes set aside where they are.
#[test]
fn a_note_step_s_replace_leaves_notes_set_aside() {
    let d = tempfile::tempdir().unwrap();
    super::set_aside(d.path(), &notes(&["aside"])).unwrap();
    assert_eq!(replace(d.path(), &notes(&["note"]), &[]).unwrap(), ["note"]);
    super::snapshot(d.path());
    assert_eq!(kept(d.path()).unwrap(), ["note", "aside"]);
}
