//! Answers handed in by `--answers`, one JSON object by task id, rather than by the answer files.

use serde_json::Value;

use super::{attested, ids, scratch, start, submit};

#[test]
fn answers_handed_in_by_file_end_the_audit() {
    let s = scratch(&["tool.py"]);
    let first = start(&s, &[]);
    let answers: serde_json::Map<String, Value> = ids(&first)
        .into_iter()
        .map(|id| {
            let answer = attested(&s, &id);
            (id, answer)
        })
        .collect();
    let file = s.run.join("given.json");
    std::fs::write(&file, Value::Object(answers).to_string()).unwrap();
    let done = submit(&s, &["--answers", file.to_str().unwrap()]);
    assert_eq!(done["verdict"], "Approve", "{done}");
}

/// `--host-error <id>=<line>` names the error a task's host reported in its failure (realm
/// @nick/craft, node #639).
#[test]
fn a_host_error_handed_in_names_the_task_s_failure() {
    let s = scratch(&["tool.py"]);
    let first = start(&s, &[]);
    let id = ids(&first)[0].clone();
    let reported = format!("{id}=provider.internal: upstream exploded");
    // Beside the answers handed in, which leave the task out (realm @nick/craft, node #639).
    let none = s.run.join("none.json");
    std::fs::write(&none, "{}").unwrap();
    submit(
        &s,
        &[
            "--host-error",
            &reported,
            "--answers",
            none.to_str().unwrap(),
        ],
    );
    let error = |s: &super::Scratch| {
        let state: Value =
            serde_json::from_str(&std::fs::read_to_string(s.run.join("state.json")).unwrap())
                .unwrap();
        let tasks = state["tasks"].as_array().unwrap().clone();
        tasks.into_iter().find(|t| t["id"] == id.as_str()).unwrap()["error"].clone()
    };
    assert_eq!(
        error(&s),
        "no answer was submitted; its host reported: provider.internal: upstream exploded"
    );
    submit(&s, &["--host-error", &reported]);
    let state: Value =
        serde_json::from_str(&std::fs::read_to_string(s.run.join("state.json")).unwrap()).unwrap();
    let task = state["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == id.as_str())
        .unwrap();
    assert_eq!(
        task["error"],
        "no answer came back; its host reported: provider.internal: upstream exploded",
        "{task}"
    );
}
