//! A review recovered from its brief status, for a driver that could not copy the full one (realm
//! @nick/craft, node #522): a run the binary ended is answered by that brief status, its record
//! filed again first when it did not land; never by a finished step, which it does not embed.

use serde_json::{Value, json};

use super::super::super::reviewed::ended;
use super::{Fake, Unasked, args};

fn brief(done: bool, record: &str, kept: bool) -> Value {
    json!({"run": "/tmp/run-r", "brief": true, "phase": if done { "done" } else { "lenses" },
        "round": 2, "done": done, "stopped": false, "verdict": "Block", "line": "Block — 1 High",
        "report": "/tmp/run-r/report.md",
        "filing": {"record": record, "kept": kept, "pending": 0, "lost": []}})
}

#[test]
fn a_run_the_binary_ended_and_filed_is_answered_by_its_brief_status() {
    let f = Fake {
        briefs: vec![brief(true, "filed", true)].into(),
        ..Fake::default()
    };
    let got = ended(&args(false, None, true), &f, &Unasked).unwrap();
    assert_eq!(got["ending"], json!("unread"), "{got}");
    assert_eq!(got["brief"]["line"], json!("Block — 1 High"));
    assert_eq!(*f.asked.borrow(), ["hold", "brief"]);
}

#[test]
fn a_record_that_did_not_land_is_refiled_then_the_brief_status_asked_again() {
    for (second, record) in [
        (Some(brief(true, "filed", true)), "filed"),
        // A brief status that keeps no step names no end the first one did not.
        (Some(brief(true, "filed", false)), "failed"),
        (None, "failed"),
    ] {
        let f = Fake {
            briefs: std::iter::once(brief(true, "failed", true))
                .chain(second)
                .collect::<Vec<_>>()
                .into(),
            refiled: Some(json!({"done": true, "verdict": "Block"})),
            ..Fake::default()
        };
        let got = ended(&args(false, None, true), &f, &Unasked).unwrap();
        assert_eq!(got["ending"], json!("unread"), "{got}");
        assert_eq!(got["brief"]["filing"]["record"], json!(record), "{got}");
        assert_eq!(*f.asked.borrow(), ["hold", "brief", "refile", "brief"]);
    }
}

#[test]
fn a_brief_status_with_no_step_kept_is_unrecorded_or_stopped() {
    let unrecorded = Fake {
        briefs: vec![brief(true, "none", false)].into(),
        ..Fake::default()
    };
    let got = ended(&args(false, None, true), &unrecorded, &Unasked).unwrap();
    assert_eq!(got["ending"], json!("unrecorded"), "{got}");
    for stands in [
        brief(false, "none", false),
        json!({"round": 2, "phase": "lenses"}),
    ] {
        let f = Fake {
            briefs: vec![stands].into(),
            ..Fake::default()
        };
        let got = ended(&args(false, Some("weekly"), true), &f, &Unasked).unwrap();
        assert_eq!(
            (&got["ending"], &got["cause"], &got["standing"]),
            (
                &json!("stopped"),
                &json!("limit"),
                &json!("round 2, phase lenses")
            ),
            "{got}"
        );
    }
}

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
    let got = ended(&args(false, Some("weekly"), true), &f, &Unasked).unwrap();
    assert_eq!(
        got["ending"],
        json!("unread"),
        "as the full status ends it: {got}"
    );
    assert_eq!(got["brief"], held);
    assert_eq!(*f.asked.borrow(), ["hold", "brief"]);
}

#[test]
fn a_finished_kept_brief_status_that_names_no_verdict_stands_where_it_is() {
    let mut nameless = brief(true, "none", true);
    nameless.as_object_mut().unwrap().remove("verdict");
    let f = Fake {
        briefs: vec![nameless].into(),
        ..Fake::default()
    };
    let got = ended(&args(false, None, true), &f, &Unasked).unwrap();
    assert_eq!(got["ending"], json!("stopped"), "{got}");
}

#[test]
fn a_finished_run_with_no_filing_ends_on_its_brief_status_never_stopped() {
    for (verdict, ending) in [(true, "unread"), (false, "unrecorded")] {
        let mut done = brief(true, "none", false);
        let o = done.as_object_mut().unwrap();
        o.remove("filing");
        if !verdict {
            o.remove("verdict");
        }
        let f = Fake {
            briefs: vec![done].into(),
            ..Fake::default()
        };
        let got = ended(&args(false, Some("weekly"), true), &f, &Unasked).unwrap();
        assert_eq!(got["ending"], json!(ending), "{got}");
        assert_eq!(*f.asked.borrow(), ["hold", "brief"]);
    }
}

#[test]
fn a_refile_that_failed_is_said_in_the_brief_status_it_ends_on() {
    let f = Fake {
        briefs: vec![brief(true, "failed", true)].into(),
        ..Fake::default()
    };
    let got = ended(&args(false, None, true), &f, &Unasked).unwrap();
    assert_eq!(got["ending"], json!("unread"), "{got}");
    assert_eq!(
        got["brief"]["filing"]["lost"],
        json!(["the record's refiling — the store is down"]),
        "{got}"
    );
    assert_eq!(*f.asked.borrow(), ["hold", "brief", "refile"]);
}
