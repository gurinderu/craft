//! Which answers last for a later run of the same head.

use super::{Answer, GraphError, keeps, lasting};
use crate::consumers::cbm::CbmError;

#[test]
fn only_a_question_the_time_cut_or_a_graph_without_numbers_lasts() {
    assert!(lasting(&GraphError::Spent { what: "x" }));
    assert!(lasting(&GraphError::NoNumbers));
    assert!(lasting(&GraphError::Cbm(CbmError::TimeBound)));
    let limit = std::time::Duration::from_secs(2);
    assert!(lasting(&GraphError::Cbm(CbmError::Timeout(limit))));
    assert!(!lasting(&GraphError::Moved {
        project: "p".into(),
        during: "x"
    }));
    for transient in [
        CbmError::Stopped,
        CbmError::Spawn("x".into()),
        CbmError::Output("x".into()),
        CbmError::Graph("x".into()),
    ] {
        assert!(!lasting(&GraphError::Cbm(transient.clone())), "{transient}");
    }
}

#[test]
fn a_time_cut_is_not_kept_when_the_index_was_unsettled() {
    let spent = GraphError::Cbm(CbmError::TimeBound);
    assert!(keeps(&spent, false));
    assert!(!keeps(&spent, true));
    assert!(keeps(&GraphError::Spent { what: "x" }, false));
    assert!(!keeps(&GraphError::Spent { what: "x" }, true));
    assert!(!keeps(&GraphError::Cbm(CbmError::Graph("x".into())), false));
}

#[test]
fn a_graph_holding_no_numbers_is_kept_even_when_the_index_was_unsettled() {
    assert!(keeps(&GraphError::NoNumbers, false));
    assert!(keeps(&GraphError::NoNumbers, true));
}

#[test]
fn an_index_that_was_not_ready_is_not_kept_whatever_stopped_it() {
    let changed = crate::gate::lines::Lines::parse("");
    for why in [
        GraphError::Cbm(CbmError::TimeBound),
        GraphError::Spent { what: "x" },
        GraphError::NoNumbers,
    ] {
        let (answer, lasts) = Answer::of(Err(why), &[], &changed, true);
        assert!(!lasts && !answer.skipped.is_empty(), "{answer:?}");
    }
}

#[test]
fn an_answer_not_kept_is_asked_again_but_not_one_with_nothing_to_ask() {
    let changed = crate::gate::lines::Lines::parse("");
    let again = |why| Answer::of(Err(why), &[], &changed, true).0.again;
    assert!(again(GraphError::Cbm(CbmError::TimeBound)));
    assert!(!again(GraphError::NothingToAsk));
    assert!(Answer::stopped().again);
}
