//! A later round's mark quoting a note — its opening or the whole of it — stays whole: only the
//! note's first occurrence, where the memory appended it, leaves (realm @nick/craft, node #847).

use super::super::rules::rule;
use super::{covered, decided, marked, reopened};

#[test]
fn a_mark_quoting_a_notes_opening_stays_whole() {
    let marks = [" — fix incomplete: it still says · REJECTED BEFORE: no (decision x)"];
    assert_eq!(
        reopened(decided("1 is intended"), &marks),
        marked("w", &marks)
    );
    let marks = [" (reopened: · COVERED BY PROJECT RULE: t)"];
    assert_eq!(reopened(covered(rule()), &marks), marked("w", &marks));
}

#[test]
fn a_mark_quoting_the_whole_note_keeps_its_copy() {
    for (row, opening) in [
        (decided("1 is intended"), " — fix incomplete: it still says"),
        (covered(rule()), " (reopened: it quotes"),
    ] {
        let mark = format!("{opening}{}", row.set_aside_note);
        let marks = [mark.as_str()];
        let why = reopened(row.clone(), &marks);
        assert_eq!(why, marked("w", &marks), "{row:?}");
        assert_eq!(why.matches(row.set_aside_note.as_str()).count(), 1, "{why}");
    }
}
