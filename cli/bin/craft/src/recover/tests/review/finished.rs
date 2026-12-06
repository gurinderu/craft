//! A review the binary finished, or holds stopped, recovered from its full status: it ends as the
//! binary left it, its record filed again only when it did not land; one finished with no step
//! kept is unrecorded, nothing filed.

use serde_json::{Value, json};

use super::super::super::reviewed::ended;
use super::{Fake, Unasked, args, finished, nowhere, status};

#[test]
fn a_run_the_binary_finished_and_filed_ends_as_it_left_it_with_nothing_refiled() {
    let f = Fake {
        status: Some(status(true, "filed", Some(&finished("filed")))),
        ..Fake::default()
    };
    let got = ended(&args(false, Some("weekly"), false), &f, &Unasked, None).unwrap();
    assert_eq!(got["ending"], json!("finished"), "{got}");
    assert_eq!(got["step"]["verdict"], json!("Block"));
    assert!(
        got["step"].get("ledger").is_none(),
        "printed for the host: {got}"
    );
    assert_eq!(got["run"], json!(nowhere().display().to_string()));
    assert_eq!(*f.asked.borrow(), ["hold", "status"]);
}

#[test]
fn a_finished_run_whose_record_did_not_land_is_refiled_and_ends_as_the_refile_left_it() {
    for (refiled, verdict, lost) in [
        (
            Some(json!({"done": true, "verdict": "Refiled"})),
            "Refiled",
            None,
        ),
        (Some(json!({"done": false, "tasks": []})), "Block", None),
        (
            None,
            "Block",
            Some("the record's refiling — the store is down"),
        ),
    ] {
        let f = Fake {
            status: Some(status(true, "failed", Some(&finished("failed")))),
            refiled,
            ..Fake::default()
        };
        let got = ended(&args(false, None, false), &f, &Unasked, None).unwrap();
        assert_eq!(got["step"]["verdict"], json!(verdict), "{got}");
        let said = got.pointer("/step/filing/lost/0").and_then(Value::as_str);
        assert_eq!(said, lost, "a refile that failed says why: {got}");
        assert_eq!(*f.asked.borrow(), ["hold", "status", "refile"]);
    }
}

#[test]
fn a_finished_run_with_no_filing_is_unrecorded_never_stopped() {
    // No filing.json: a run recording nothing, or one whose filing is lost or unreadable.
    let mut done = status(true, "none", None);
    done.as_object_mut().unwrap().remove("filing");
    let f = Fake {
        status: Some(done),
        ..Fake::default()
    };
    let got = ended(&args(false, Some("weekly"), false), &f, &Unasked, None).unwrap();
    assert_eq!(
        (&got["ending"], &got["verdict"]),
        (&json!("unrecorded"), &json!("Block")),
        "{got}"
    );
    assert_eq!(*f.asked.borrow(), ["hold", "status"]);
}

#[test]
fn a_held_stop_is_never_refiled() {
    let mut held = status(false, "none", Some(&finished("none")));
    held["stopped"] = json!({"cause": "limit", "text": "weekly"});
    let f = Fake {
        status: Some(held),
        ..Fake::default()
    };
    let got = ended(&args(false, None, false), &f, &Unasked, None).unwrap();
    assert_eq!(got["ending"], json!("finished"), "{got}");
    assert_eq!(*f.asked.borrow(), ["hold", "status"]);
}

#[test]
fn a_finished_run_that_kept_no_step_is_unrecorded_and_files_nothing() {
    let f = Fake {
        status: Some(status(true, "none", None)),
        ..Fake::default()
    };
    let got = ended(&args(false, None, false), &f, &Unasked, None).unwrap();
    assert_eq!(
        (&got["ending"], &got["verdict"], &got["report"]),
        (
            &json!("unrecorded"),
            &json!("Block"),
            &json!("/tmp/run-r/report.md")
        )
    );
}
