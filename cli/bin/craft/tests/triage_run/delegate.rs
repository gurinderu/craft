use std::io::{BufRead, BufReader, Write};
use std::process::Stdio;

use serde_json::{Value, json};

use super::fixture::{Bench, read};

#[test]
fn delegated_tasks_use_the_same_answer_loop_and_never_spawn_the_host() {
    let b = Bench::new();
    let mut child = b
        .delegated("opencode", "ok")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let events = BufReader::new(child.stderr.take().unwrap());
    let mut tasks = Vec::new();
    let mut result = Value::Null;
    for line in events.lines() {
        let line = line.unwrap();
        let event: Value = serde_json::from_str(&line).unwrap();
        assert!(
            result.is_null(),
            "the result is the last event: after it came {line:?}"
        );
        if event["type"] == "triage_result" {
            result = event.clone();
        }
        if event["type"] != "task" {
            continue;
        }
        assert_eq!(event["cwd"], json!(b.path("repo")));
        assert_eq!(event["agent"], "review-task");
        let id = event["id"].as_str().unwrap();
        let answer = if id == "plan" {
            json!({"plan_markdown":"body", "summary":"delegated", "ledger":[]})
        } else {
            json!({"source":"review","findings":[]})
        };
        let mut reply =
            json!({"key":event["key"],"text":format!("```craft-answer\n{answer}\n```")});
        if id == "gather-report" {
            // The plugin's spend of its child session (realm @nick/craft, node #904); the plan's
            // reply carries none, as an older plugin's or 1.x's does.
            reply["tokens"] =
                json!({"input":4,"output":247,"cache_read":34696,"cache_write":28053});
            reply["cost_usd"] = json!(0.004);
        }
        writeln!(input, "{reply}").unwrap();
        input.flush().unwrap();
        tasks.push(id.to_owned());
    }
    drop(input);
    let out = child.wait_with_output().unwrap();
    b.expect(&out, 0);
    assert_eq!(tasks, ["gather-report", "plan"]);
    assert_eq!(result["exit_code"], 0);
    assert_eq!(result["summary"], "delegated");
    assert!(b.calls().is_empty());
    assert_eq!(read(&b.path("run/record.json"))["runtime"], "opencode");
    let ledger = std::fs::read_to_string(b.path("run/tasks.jsonl")).unwrap();
    let mut spent: Vec<(String, Value, Value, Value)> = ledger
        .lines()
        .map(|l| serde_json::from_str::<Value>(l).unwrap())
        .filter(|l| l["type"] == "attempt")
        .map(|l| {
            (
                l["id"].as_str().unwrap().to_owned(),
                l["backend"].clone(),
                l["tokens"].clone(),
                l["costUsd"].clone(),
            )
        })
        .collect();
    spent.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(
        spent,
        [
            (
                "gather-report".to_owned(),
                json!("opencode-delegated"),
                json!({"input":4,"output":247,"cacheRead":34696,"cacheWrite":28053,"total":63000}),
                json!(0.004)
            ),
            (
                "plan".to_owned(),
                json!("opencode-delegated"),
                Value::Null,
                Value::Null
            )
        ]
    );
}

/// A delegated task whose first reply carried no answer still spent what the plugin said: its
/// `unanswered` attempt keeps it, and the retry that answered is an attempt of its own (realm
/// @nick/craft, node #892).
#[test]
fn a_delegated_reply_with_no_answer_keeps_its_spend_on_its_attempt() {
    let b = Bench::new();
    let mut child = b
        .delegated("opencode", "ok")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut asked_plan = 0;
    for line in BufReader::new(child.stderr.take().unwrap()).lines() {
        let event: Value = serde_json::from_str(&line.unwrap()).unwrap();
        if event["type"] != "task" {
            continue;
        }
        let id = event["id"].as_str().unwrap();
        let answer = if id == "plan" {
            json!({"plan_markdown":"body", "summary":"delegated", "ledger":[]})
        } else {
            json!({"source":"review","findings":[]})
        };
        let mut reply =
            json!({"key":event["key"],"text":format!("```craft-answer\n{answer}\n```")});
        if id == "plan" {
            asked_plan += 1;
            if asked_plan == 1 {
                reply["text"] = json!("I could not finish the plan.");
                reply["tokens"] = json!({"input":1,"output":2,"cache_read":3,"cache_write":4});
                reply["cost_usd"] = json!(0.5);
            }
        }
        writeln!(input, "{reply}").unwrap();
        input.flush().unwrap();
    }
    drop(input);
    let out = child.wait_with_output().unwrap();
    b.expect(&out, 0);
    assert_eq!(
        asked_plan, 2,
        "the task with no answer was handed out again"
    );
    let ledger = std::fs::read_to_string(b.path("run/tasks.jsonl")).unwrap();
    let plan: Vec<(Value, Value, Value)> = ledger
        .lines()
        .map(|l| serde_json::from_str::<Value>(l).unwrap())
        .filter(|l| l["type"] == "attempt" && l["id"] == "plan")
        .map(|l| {
            (
                l["got"].clone(),
                l["tokens"]["total"].clone(),
                l["costUsd"].clone(),
            )
        })
        .collect();
    assert_eq!(
        plan,
        [
            (json!("unanswered"), json!(10), json!(0.5)),
            (json!("answered"), Value::Null, Value::Null)
        ]
    );
}
