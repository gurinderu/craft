//! `craft audit recover` over a finished pass whose record did not land: filed again through
//! `submit --resume` bound against the plugin root given, its ending the step that re-file
//! printed; over a pass the binary did not finish: filed INCOMPLETE as an audit, for the cause the
//! driver saw (realm @nick/craft, node #731).

use craft_review::filing::{StopCause, UNFINISHED};
use serde_json::{Value, json};

use super::{Scratch, attested, craft, ok, scratch, start, submit};

/// The run's tasks answered clean, each round submitted, until the pass ends (eight rounds at most).
fn finished(s: &Scratch, first: Value) -> Value {
    let mut step = first;
    for _ in 0..8 {
        let tasks = step.get("tasks").and_then(Value::as_array).cloned();
        let Some(tasks) = tasks.filter(|_| step.get("done") != Some(&json!(true))) else {
            break;
        };
        for t in tasks {
            let (id, file) = (t.get("id"), t.get("answerFile"));
            let (id, file) = (id.and_then(Value::as_str), file.and_then(Value::as_str));
            std::fs::write(file.unwrap(), attested(s, id.unwrap()).to_string()).unwrap();
        }
        step = submit(s, &[]);
    }
    step
}

#[test]
fn a_finished_pass_whose_record_did_not_land_is_filed_again_by_its_recovery() {
    let s = scratch(&["tool.py"]);
    // The store is a file: the pass's record cannot land.
    let store = s.home.join(".craft/runs");
    std::fs::create_dir_all(store.parent().unwrap()).unwrap();
    std::fs::write(&store, "not a directory").unwrap();
    let first = start(&s, &[]);
    let done = finished(&s, first);
    assert_eq!(done["done"], json!(true), "{done}");
    assert_eq!(done["filing"]["record"], json!("failed"), "{done}");
    std::fs::remove_file(&store).unwrap();
    let (run, root) = (
        s.run.display().to_string(),
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../integrations/claude-code")
            .display()
            .to_string(),
    );
    let got = ok(&craft(
        &s,
        &["audit", "recover", "--run", &run, "--craft-root", &root],
    ));
    assert_eq!(got["ending"], json!("finished"), "{got}");
    assert_eq!(got["step"]["filing"]["record"], json!("filed"), "{got}");
    let index = std::fs::read_to_string(store.join("index.jsonl")).unwrap();
    assert_eq!(index.lines().count(), 1, "{index}");
}

#[test]
fn an_unfinished_pass_is_filed_incomplete_as_an_audit_for_the_cause_the_driver_saw() {
    let s = scratch(&["tool.py"]);
    let first = start(&s, &[]);
    assert_ne!(first["done"], json!(true), "{first}");
    let run = s.run.display().to_string();
    let got = ok(&craft(
        &s,
        &["audit", "recover", "--run", &run, "--limit", "weekly"],
    ));
    assert_eq!(
        (&got["ending"], &got["cause"], &got["filed"]["filed"]),
        (&json!("stopped"), &json!("limit"), &json!(true)),
        "{got}"
    );
    let file = got["filed"]["file"].as_str().unwrap();
    let rec: Value = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    assert_eq!(
        (&rec["name"], &rec["verdict"], &rec["notRun"]),
        (
            &json!("audit"),
            &json!("INCOMPLETE"),
            &json!([UNFINISHED, StopCause::Limit.note()])
        ),
        "{rec}"
    );
}

#[test]
fn a_pass_recovered_stopped_refuses_a_plain_submit_and_goes_on_by_resume() {
    let s = scratch(&["tool.py"]);
    start(&s, &[]);
    let run = s.run.display().to_string();
    let got = ok(&craft(&s, &["audit", "recover", "--run", &run]));
    assert_eq!(got["filed"]["filed"], json!(true), "{got}");
    let state = std::fs::read(s.run.join("state.json")).unwrap();
    let plain = craft(&s, &["audit", "submit", "--run", &run]);
    let said = String::from_utf8_lossy(&plain.stderr);
    assert!(!plain.status.success(), "{said}");
    assert!(said.contains("a recovery marked the run in "), "{said}");
    assert!(
        said.contains(&format!("`craft audit submit --run '{run}' --resume`")),
        "the refusal names the audit's own resume: {said}"
    );
    assert_eq!(
        std::fs::read(s.run.join("state.json")).unwrap(),
        state,
        "nothing taken"
    );
    let index = s.home.join(".craft/runs/index.jsonl");
    let records = || std::fs::read_to_string(&index).unwrap().lines().count();
    assert_eq!(records(), 1, "the INCOMPLETE record alone");
    let resumed = submit(&s, &["--resume"]);
    assert_ne!(resumed["done"], json!(true), "{resumed}");
    assert!(
        !craft_step::recovered::marked(&s.run),
        "cleared by the resume's save"
    );
    submit(&s, &[]);
    assert_eq!(records(), 1);
}
