//! A review read in brief whose step is kept while it is not done: held stopped, it ends on that
//! stop, never filed again; gone on past the stop, with none of its own, it stands where it is.

use serde_json::json;

use super::super::super::super::reviewed::ended;
use super::super::{Fake, Unasked, args};
use super::brief;

#[test]
fn a_held_stop_read_in_brief_ends_on_that_stop_never_refiled_nor_filed_again() {
    // Held on the usage limit: its stop step kept, the run not done, no verdict of its own.
    let mut held = brief(false, "failed", true);
    let o = held.as_object_mut().unwrap();
    o.remove("verdict");
    o.insert("stopped".into(), json!(true));
    let f = Fake {
        briefs: vec![held.clone()].into(),
        ..Fake::default()
    };
    let got = ended(&args(false, Some("weekly"), true), &f, &Unasked, None).unwrap();
    assert_eq!(
        got["ending"],
        json!("unread"),
        "as the full status ends it: {got}"
    );
    assert_eq!(got["brief"], held);
    assert_eq!(*f.asked.borrow(), ["hold", "brief"]);
}

/// Only a stop whose step is kept ends on it — the step a resume files again — so the driver's
/// notice of a held stop whose record did not land is said of that stop alone: one held with no
/// step kept stands where it is.
#[test]
fn a_held_stop_with_no_step_kept_stands_where_it_is_read_in_brief() {
    let mut held = brief(false, "failed", false);
    let o = held.as_object_mut().unwrap();
    o.remove("verdict");
    o.insert("stopped".into(), json!(true));
    let f = Fake {
        briefs: vec![held].into(),
        ..Fake::default()
    };
    let got = ended(&args(false, Some("weekly"), true), &f, &Unasked, None).unwrap();
    assert_eq!(
        (&got["ending"], &got["standing"]),
        (&json!("stopped"), &json!("round 2, phase lenses")),
        "{got}"
    );
    assert_eq!(*f.asked.borrow(), ["hold", "brief"], "nothing filed again");
}

#[test]
fn a_run_gone_on_past_a_kept_stop_stands_where_it_is_read_in_brief() {
    // The old stop step kept, the brief status saying no stop of its own: not held.
    for stopped in [json!(false), json!({"cause": "limit"}), json!(null)] {
        let mut on = brief(false, "filed", true);
        on["stopped"] = stopped;
        let f = Fake {
            briefs: vec![on].into(),
            ..Fake::default()
        };
        let got = ended(&args(false, Some("weekly"), true), &f, &Unasked, None).unwrap();
        assert_eq!(
            (&got["ending"], &got["cause"], &got["standing"]),
            (
                &json!("stopped"),
                &json!("limit"),
                &json!("round 2, phase lenses")
            ),
            "{got}"
        );
        assert_eq!(*f.asked.borrow(), ["hold", "brief"]);
    }
}
