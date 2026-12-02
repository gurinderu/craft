//! `craft audit recover` over a finished pass whose record did not land: filed again through
//! `submit --resume` bound against the plugin root given, its ending the step that re-file
//! printed (realm @nick/craft, node #731).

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
