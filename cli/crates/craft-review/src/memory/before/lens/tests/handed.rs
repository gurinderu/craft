//! A lens's set-aside stands only on a record its own prompt showed, over a finding in its scope
//! (realm @nick/craft, nodes #874, #230).

use serde_json::json;

use super::{AT, back, item, judged, slot};
use crate::memory::before::tests::{decision, finding, repo};

#[test]
fn a_finding_outside_the_records_scope_goes_back_saying_so() {
    let (t, head) = repo();
    let d = decision(&head, true);
    let mut elsewhere = finding("Medium");
    elsewhere["file"] = json!("src/b.rs");
    let why = back(
        t.path(),
        vec![d.clone()],
        item(&d.id, &elsewhere, AT, true, ""),
        vec![],
        true,
    );
    assert!(
        why.contains(
            "its file `src/b.rs` lies outside record decision-0000000001's scope `src/a.rs`"
        ),
        "{why}"
    );
}

/// Why the set-aside of a Medium on `d` goes back when its prompt showed `shown`; '' when it stands.
fn with_shown(shown: serde_json::Value) -> String {
    let (t, head) = repo();
    let d = decision(&head, true);
    let mut it = item(&d.id, &finding("Medium"), AT, true, "");
    it["shownRecords"] = shown;
    back(t.path(), vec![d], it, vec![], true)
}

#[test]
fn a_record_its_prompt_showed_stands() {
    assert_eq!(with_shown(json!(["decision-0000000001"])), "");
}

#[test]
fn a_withheld_record_or_one_shown_to_another_slice_goes_back() {
    // Withheld: named only in the cut line, or shown to another slice's prompt and not this one's.
    for shown in [json!([]), json!(["decision-0000000002"])] {
        let why = with_shown(shown);
        assert!(
            why.contains("record decision-0000000001 was not shown to its lens"),
            "{why}"
        );
    }
}

#[test]
fn a_set_aside_kept_before_the_shown_records_were_cites_none() {
    let (t, head) = repo();
    let d = decision(&head, true);
    let mut it = item(&d.id, &finding("Medium"), AT, true, "");
    it.as_object_mut().unwrap().remove("shownRecords");
    let (m, kept, _) = judged(
        t.path(),
        vec![d.clone()],
        vec![it],
        vec![],
        &slot(&d, false),
    );
    assert!(m.set_aside.is_empty());
    assert!(
        kept[0]["why"]
            .as_str()
            .unwrap()
            .contains("was not shown to its lens"),
        "{kept:?}"
    );
}

/// A lens is shown a record's title cut at 200 chars, and the cut may lose the clause that narrows
/// it: its set-aside on such a record goes back to verification, the judge reading the whole
/// title (realm @nick/craft, node #987); one on a title shown whole stands.
#[test]
fn a_set_aside_on_a_title_its_lens_saw_cut_goes_back_and_one_shown_whole_stands() {
    let (t, head) = repo();
    let f = finding("Medium");
    let at = |title: String| {
        let d = crate::memory::PriorDecision {
            title,
            ..decision(&head, false)
        };
        let it = item(&d.id, &f, AT, true, "");
        back(t.path(), vec![d], it, vec![], true)
    };
    assert_eq!(at("a".repeat(200)), "", "a title shown whole");
    let cut = at(format!("{} but only in test code", "a".repeat(200)));
    assert!(
        cut.contains("title is longer than its lens was shown — a lens sets nothing aside on a title it saw cut"),
        "{cut}"
    );
}

/// A lens is shown a record's reason cut at 600 chars, and the cut may lose a condition that
/// narrows it: its set-aside on such a record goes back to verification (realm @nick/craft,
/// node #987); one on a reason shown whole stands.
#[test]
fn a_set_aside_on_a_reason_its_lens_saw_cut_goes_back_and_one_shown_whole_stands() {
    let (t, head) = repo();
    let f = finding("Medium");
    let at = |reason: String| {
        let d = crate::memory::PriorDecision {
            reason,
            ..decision(&head, false)
        };
        let it = item(&d.id, &f, AT, true, "");
        back(t.path(), vec![d], it, vec![], true)
    };
    assert_eq!(at("a".repeat(600)), "", "a reason shown whole");
    assert_eq!(
        at(format!("{}  {}", "a".repeat(300), "a".repeat(299))),
        "",
        "600 chars once plain::line collapses whitespace"
    );
    for long in [
        "a".repeat(601),
        format!("{} but only when flag X is off", "a".repeat(1575)),
    ] {
        let cut = at(long);
        assert!(
            cut.contains("reason is longer than its lens was shown — a lens sets nothing aside on a reason it saw cut"),
            "{cut}"
        );
        assert!(cut.contains("no judge reads a record's reason"), "{cut}");
    }
}
