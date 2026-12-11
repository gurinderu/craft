//! The Workflow's answer held to the JavaScript `finishedTriageAnswer` it replaced, read through
//! `statusStep` and `triageFinished` as its driver read a step: `content/parity/triage-answer-cases.json`,
//! frozen golden data edited by hand (realm @nick/craft, node #562).

use serde_json::Value;

use super::with_answer;

const CASES: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../content/parity/triage-answer-cases.json"
));

#[test]
fn every_case_is_answered_as_the_workflow_answered_it() {
    let file: Value = serde_json::from_str(CASES).unwrap();
    let cases = file["cases"].as_array().unwrap();
    assert!(cases.len() >= 15, "the cases were not found");
    for c in cases {
        let name = c["name"].as_str().unwrap();
        let out = with_answer(c["step"].clone());
        let want = c["answer"].as_str();
        assert_eq!(out.get("answer").and_then(Value::as_str), want, "{name}");
        let mut rest = out.clone();
        if let Some(o) = rest.as_object_mut() {
            o.remove("answer");
        }
        assert_eq!(rest, c["step"], "{name}: the step otherwise as it was");
    }
}

/// A plan file a driver could quote, as `absolutePath` read it: Unix's or a drive's, no control
/// character among its characters.
#[test]
fn a_plan_file_is_read_as_the_driver_read_an_absolute_path() {
    for (path, quoted) in [
        ("/r/plan.json", true),
        ("/r/my plan.json", true),
        ("C:\\r\\plan.json", true),
        ("c:/r/plan.json", true),
        ("C:plan.json", false),
        ("1:/plan.json", false),
        ("plan.json", false),
        ("/r/pl\u{7f}an.json", false),
        ("/r/pl\nan.json", false),
        ("/r/pl\u{85}an.json", true),
    ] {
        assert_eq!(super::absolute(path), quoted, "{path:?}");
    }
}

/// A stop with no text is said as a stop with no line, whatever its cause, as `stopNoteOf` said
/// it.
#[test]
fn a_held_stop_with_no_text_is_the_run_stopped() {
    for cause in ["limit", "deaths"] {
        let status = serde_json::json!({"run": "/r", "done": false, "stopped": {"cause": cause, "text": ""}});
        let answer = with_answer(status)["answer"].as_str().unwrap().to_owned();
        assert!(
            answer.starts_with("## Triage\n\n⚠️ INCOMPLETE — the run stopped. The run is in /r."),
            "{cause}: {answer}"
        );
    }
}
