//! A review the binary did not end, recovered from its full status: it stops where it stands, filed
//! INCOMPLETE for the cause the driver saw — one gone on past a stop it kept included —; a status
//! that cannot be read leaves completion unknown and files nothing (realm @nick/craft, node #731).

use serde_json::json;

use super::super::super::reviewed::ended;
use super::{Fake, Unasked, args, finished, status};

/// The limit a lost step was seen to stop on once the pace gave up on the request rate: filed for
/// the rate, not the usage limit (realm @nick/craft, node #889).
fn rate() -> String {
    format!("{}: 429 Too Many Requests", craft_step::stop::RATE_GIVE_UP)
}

#[test]
fn a_run_gone_on_past_a_kept_stop_stands_where_it_is_and_is_filed_for_its_cause() {
    // A resume that saved the run going on, then died before its filing opened a new segment: the
    // old stop step is still kept, but the status says no stop of its own.
    for stopped in [None, Some(json!(null)), Some(json!(true))] {
        let mut on = status(false, "filed", Some(&finished("filed")));
        if let Some(s) = stopped {
            on["stopped"] = s;
        }
        let f = Fake {
            status: Some(on),
            ..Fake::default()
        };
        let got = ended(&args(false, Some("weekly"), false), &f, &Unasked, None).unwrap();
        assert_eq!(
            (&got["ending"], &got["cause"], &got["standing"]),
            (
                &json!("stopped"),
                &json!("limit"),
                &json!("round 2, phase verify")
            ),
            "{got}"
        );
    }
}

#[test]
fn a_status_that_cannot_be_read_leaves_completion_unknown_and_files_nothing() {
    let rate = rate();
    for (harness, limit, cause) in [
        (false, None, "step"),
        (false, Some("weekly"), "limit"),
        (false, Some(rate.as_str()), "rate"),
        (true, Some("weekly"), "harness"),
    ] {
        for brief in [false, true] {
            let got = ended(
                &args(harness, limit, brief),
                &Fake::default(),
                &Unasked,
                None,
            )
            .unwrap();
            assert_eq!(
                (&got["ending"], &got["cause"]),
                (&json!("unknown"), &json!(cause)),
                "{got}"
            );
            assert_eq!(got["failed"], json!("status"), "{got}");
            let failure = got["failure"].as_str().unwrap();
            assert!(failure.contains("reading the run state: gone"), "{got}");
        }
    }
}

#[test]
fn a_run_the_binary_did_not_finish_stops_where_it_stands_and_is_filed_for_its_cause() {
    let rate = rate();
    for (harness, limit, cause) in [
        (false, None, "step"),
        (false, Some("weekly"), "limit"),
        (false, Some(rate.as_str()), "rate"),
        (true, Some("weekly"), "harness"),
    ] {
        for record in [None, Some(json!({"phase": "verify", "round": 2}))] {
            let f = Fake {
                status: Some(
                    record
                        .clone()
                        .unwrap_or_else(|| status(false, "none", None)),
                ),
                ..Fake::default()
            };
            let got = ended(&args(harness, limit, false), &f, &Unasked, None).unwrap();
            assert_eq!(
                (
                    &got["ending"],
                    &got["cause"],
                    &got["standing"],
                    &got["phase"]
                ),
                (
                    &json!("stopped"),
                    &json!(cause),
                    &json!("round 2, phase verify"),
                    &json!("verify")
                ),
                "{got}"
            );
            // No state.json under the fake run: the filing says the record lost, never silently.
            let lost = got["filed"]["lost"][0].as_str().unwrap();
            assert!(lost.starts_with("the run record — "), "{got}");
        }
    }
}
