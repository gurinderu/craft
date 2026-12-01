use std::io::{BufRead, BufReader, Write};
use std::process::Stdio;

use serde_json::{Value, json};

use super::{executions, triage_fixture::Bench};

#[test]
fn triage_resume_has_a_new_execution_id_and_retains_attempts_after_removal() {
    let b = Bench::new();
    b.expect(&b.start("codex", "missing"), 1);
    let store = b.path("home/.craft/runs");
    let before = executions(&store).remove(0);
    assert_eq!(before.status, "interrupted");
    assert!(before.snapshot.attempts.len() >= 2);
    assert!(
        before
            .snapshot
            .attempts
            .iter()
            .all(|a| a.finished_ms.is_some())
    );
    let repeated: Vec<_> = before
        .snapshot
        .attempts
        .iter()
        .filter(|a| a.id == "gather-report")
        .collect();
    assert!(repeated.len() >= 2, "{repeated:?}");
    assert_eq!((repeated[0].attempt, repeated[1].attempt), (1, 2));
    b.expect(&b.resume("codex", "ok"), 1);
    let records = executions(&store);
    assert_eq!(records.len(), 2);
    let resumed = records
        .iter()
        .find(|r| r.snapshot.id != before.snapshot.id)
        .unwrap();
    assert_eq!(resumed.status, "interrupted");
    assert!(
        resumed.snapshot.attempts.is_empty(),
        "a terminal incomplete plan is not run again"
    );
    assert_eq!(resumed.snapshot.kind, "triage");
    assert_eq!(resumed.snapshot.run, before.snapshot.run);
    assert!(
        resumed
            .snapshot
            .report
            .as_deref()
            .unwrap()
            .ends_with("plan.json")
    );
    assert!(
        resumed
            .snapshot
            .attempts
            .iter()
            .all(|a| a.actual_models.is_empty())
    );
    std::fs::remove_dir_all(b.path("run")).unwrap();
    assert_eq!(executions(&store), records);
}

#[test]
fn a_write_refusal_warns_visibly_but_does_not_change_the_successful_outcome() {
    let b = Bench::new();
    std::fs::create_dir_all(b.path("home/.craft/runs")).unwrap();
    std::fs::write(b.path("home/.craft/runs/executions"), "blocked").unwrap();
    let out = b.start("codex", "ok");
    b.expect(&out, 0);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("live run snapshot could not be saved"),
        "{stderr}"
    );
    assert_eq!(b.index().len(), 1);
}

#[test]
fn delegated_opencode_attempts_keep_host_identity_not_requested_identity() {
    let b = Bench::new();
    let mut child = b
        .delegated("opencode", "ok")
        .args(["--models", "requested/model"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let events = BufReader::new(child.stderr.take().unwrap());
    for line in events.lines() {
        let event: Value = serde_json::from_str(&line.unwrap()).unwrap();
        if event["type"] != "task" {
            continue;
        }
        let answer = if event["id"] == "plan" {
            json!({"plan_markdown":"body", "summary":"delegated", "ledger":[]})
        } else {
            json!({"source":"review","findings":[]})
        };
        writeln!(input, "{}", json!({"key":event["key"],"text":format!("```craft-answer\n{answer}\n```"),
            "actual_agent":"observed-agent","actual_models":["p/one","q/two"],"identity_source":"opencode.assistant"})).unwrap();
        input.flush().unwrap();
    }
    drop(input);
    b.expect(&child.wait_with_output().unwrap(), 0);
    let found = executions(&b.path("home/.craft/runs"));
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].status, "finished");
    let attempts = &found[0].snapshot.attempts;
    assert_eq!(attempts.len(), 2);
    for a in attempts {
        assert_eq!(a.agent.as_deref(), Some("review-task"));
        assert_eq!(a.model.as_deref(), Some("requested/model"));
        assert_eq!(a.actual_agent.as_deref(), Some("observed-agent"));
        assert_eq!(a.actual_models, ["p/one", "q/two"]);
        assert_eq!(a.identity_source.as_deref(), Some("opencode.assistant"));
        assert_eq!(a.status, "finished");
    }
}

#[test]
fn pi_json_output_keeps_reported_models_across_the_native_loop() {
    let b = Bench::new();
    let host = b.path("host.mjs");
    let before = std::fs::read_to_string(&host).unwrap();
    let after = before.replace("else console.log('```craft-answer\\n' + answer + '\\n```');", r"else {
      console.log(JSON.stringify({type:'message_end',message:{role:'assistant',provider:'observed',model:'first',content:[]}}));
      console.log(JSON.stringify({type:'message_end',message:{role:'assistant',provider:'observed',model:'last',content:[{type:'text',text:'```craft-answer\n' + answer + '\n```'}]}}));
    }");
    assert_ne!(before, after);
    std::fs::write(&host, after).unwrap();
    b.expect(&b.start("pi", "ok"), 0);
    let found = executions(&b.path("home/.craft/runs"));
    assert_eq!(found[0].status, "finished");
    assert!(
        found[0]
            .snapshot
            .attempts
            .iter()
            .all(|a| a.actual_models == ["observed/first", "observed/last"])
    );
}
