use std::io::{BufRead, BufReader, Write};
use std::process::Stdio;

use serde_json::{Value, json};

use super::fixture::{Bench, read};

#[test]
fn delegated_tasks_use_the_same_answer_loop_and_never_spawn_the_host() {
    let b = Bench::new();
    let mut child = b
        .command("opencode", "ok")
        .args(["--delegate", "--agents", "review-task"])
        .arg("--cwd")
        .arg(b.path("repo"))
        .arg("--run-dir")
        .arg(b.path("run"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let events = BufReader::new(child.stderr.take().unwrap());
    let (mut tasks, mut result) = (0, Value::Null);
    let repo = b.path("repo").canonicalize().unwrap();
    for line in events.lines() {
        let event: Value = serde_json::from_str(&line.unwrap()).unwrap();
        assert!(
            result.is_null(),
            "the result is the last event: after it came {event}"
        );
        if event["type"] == "audit_result" {
            result = event.clone();
        }
        if event["type"] != "task" {
            continue;
        }
        assert_eq!(event["cwd"], json!(repo));
        // A dimension names what it read and ran; a lens's schema holds no such field.
        let dimension = event["id"].as_str().unwrap().starts_with("dimension-");
        let mut answer = if dimension {
            json!({"lens": "l", "findings": [], "evidence": "Evidence: read the tree"})
        } else {
            json!({"lens": "l", "findings": []})
        };
        let state = read(&b.path("run/state.json"));
        let task = state["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["id"] == event["id"])
            .unwrap();
        for path in task["rubricFiles"].as_array().unwrap() {
            std::fs::read_to_string(path.as_str().unwrap()).unwrap();
        }
        answer["rubricRead"] = task["rubricFiles"].clone();
        writeln!(
            input,
            "{}",
            json!({"key":event["key"],"text":format!("```craft-answer\n{answer}\n```")})
        )
        .unwrap();
        input.flush().unwrap();
        tasks += 1;
    }
    drop(input);
    let out = child.wait_with_output().unwrap();
    b.expect(&out, 0);
    assert!(tasks > 0);
    assert_eq!(result["exit_code"], 0);
    assert_eq!(result["verdict"], "Approve");
    assert!(b.calls().is_empty());
    assert_eq!(read(&b.path("run/record.json"))["runtime"], "opencode");
}
