//! `--all-lenses` under the reviewer's allowed list widens the repository's own reviewers, never
//! narrows them (realm @nick/craft, node #844).

use super::tests::ended;
use super::*;
use crate::composition::allow::Allowed;
use crate::extra::{not_reached, request, section};

fn list(lenses: &[&str], widened: bool) -> Allowed {
    Allowed {
        lenses: lenses.iter().map(|l| (*l).to_owned()).collect(),
        widened,
    }
}

#[test]
fn all_lenses_seeks_the_listed_reviewers_beside_what_the_run_asked() {
    let widened = list(&["extra:a", "extra:b"], true);
    let mut e = request(None, false);
    allow(&mut e, &widened);
    assert_eq!(
        (e.how, e.agents.clone(), e.sought.clone(), e.listed.clone()),
        (
            How::Listed,
            vec!["a".to_owned(), "b".to_owned()],
            vec!["a".to_owned(), "b".to_owned()],
            vec!["a".to_owned(), "b".to_owned()]
        ),
        "nothing asked: the listed ones run"
    );
    let mut e = request(None, true);
    allow(&mut e, &widened);
    assert_eq!(e.how, How::Discovered, "discovery still runs beside them");
    assert_eq!(e.sought, ["a", "b"]);
    seek(&mut e, &["a".to_owned(), "c".to_owned()], "read");
    discovered(&mut e, vec!["a".to_owned(), "c".to_owned()], "read".into());
    cut(&mut e, &widened);
    assert_eq!(
        (e.agents.as_slice(), e.cut.as_slice(), e.discovery.as_str()),
        (
            ["a".to_owned(), "c".to_owned()].as_slice(),
            ["extra:c".to_owned()].as_slice(),
            "read"
        )
    );
    assert_eq!(e.failed[0].agent, "b");
    let mut e = request(Some("a"), false);
    allow(&mut e, &widened);
    assert_eq!(e.agents, ["a", "b"]);
    assert_eq!(e.sought, ["b"], "the run vouched for a");
    let none = list(&["rust:errors"], true);
    let mut e = request(None, false);
    allow(&mut e, &none);
    assert_eq!((e.how, e.agents.len()), (How::Off, 0), "none listed: off");
}

#[test]
fn all_lenses_on_a_run_ended_before_its_lenses_names_both_the_cut_and_the_listed() {
    let mut e = request(Some("ghost"), false);
    assert_eq!(allow(&mut e, &list(&["extra:reviewer"], true)), None);
    assert_eq!(
        (e.how, e.agents.as_slice(), e.sought.as_slice()),
        (
            How::Named,
            ["ghost".to_owned(), "reviewer".to_owned()].as_slice(),
            ["reviewer".to_owned()].as_slice()
        ),
        "--all-lenses runs the run's own and seeks the listed one beside it"
    );
    let mut run = ended(&["a.zig"], e);
    not_reached(&mut run);
    let text = section(&run);
    assert!(
        text.contains(
            "Run by `--all-lenses`, though the reviewer's allowed list would cut them: extra:ghost."
        ) && text.contains("coverage gap: reviewer -- not run"),
        "{text}"
    );
    // The run's own is what its review needed; the listed one a coverage gap.
    assert!(
        run.not_run
            .iter()
            .any(|n| n.starts_with("extra lens ghost"))
            && run.not_run.iter().all(|n| !n.contains("reviewer")),
        "{:?}",
        run.not_run
    );
    assert!(
        run.capped
            .iter()
            .any(|c| c.starts_with("extra lens reviewer the reviewer's allowed list names"))
            && run.capped.iter().all(|c| !c.contains("ghost")),
        "{:?}",
        run.capped
    );
}
