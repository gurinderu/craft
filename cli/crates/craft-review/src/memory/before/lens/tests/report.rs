use serde_json::json;

use super::{AT, item, judged, slot};
use crate::memory::before::tests::{decision, finding, repo};

#[test]
fn the_report_lists_a_lens_set_aside_under_its_own_section_and_the_owner_questions() {
    let (t, head) = repo();
    let d = decision(&head, false);
    let mut other = finding("Low");
    other["line"] = json!(9);
    other["title"] = json!("an intent unshown");
    let items = vec![
        item(&d.id, &finding("Medium"), AT, true, ""),
        item(&d.id, &other, AT, true, "ships with the release"),
    ];
    let (m, _, _) = judged(
        t.path(),
        vec![d],
        items,
        vec![],
        &slot(&decision(&head, false), false),
    );
    let report = m.report(&[], &[]);
    assert!(
        report.contains("\n\n## Set aside by a lens on a checked ground (not in the verdict)\n- Medium · `src/a.rs:3` · f returns 1, not 0 · record decision-0000000001 · by the errors lens · ground checked at src/a.rs:3 returns the intended 1 · no intent claimed"),
        "{report}"
    );
    assert!(!report.contains("## Rejected before"), "{report}");
    assert!(
        report.contains("\n\n## Questions for the owner\n- record decision-0000000001 rests on an intent the history cannot show"),
        "{report}"
    );
}

#[test]
fn an_intent_checked_against_its_history_is_shown_as_its_evidence() {
    let (t, head) = repo();
    let d = decision(&head, false);
    let it = item(&d.id, &finding("Medium"), AT, true, "the flag stays off");
    let (m, _, _) = judged(t.path(), vec![d.clone()], vec![it], vec![], &slot(&d, true));
    let report = m.report(&[], &[]);
    assert!(
        report.contains("· intent: the flag stays off — checked against: History: …"),
        "{report}"
    );
    assert!(!report.contains("## Questions for the owner"), "{report}");
}
