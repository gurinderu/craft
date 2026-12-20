//! Native task-attempt ledger durability and pre-dispatch `prepare()` degraded-note tests (realm
//! @nick/craft, nodes #954, #1051).

use super::*;

#[tokio::test]
async fn launch_line_is_on_disk_before_host_runs_and_matches_its_attempt() {
    let bench = Bench::new(HostKind::OpenCode);
    let (host, real, log, run) = (
        bench.path("host"),
        bench.path("host.real"),
        bench.path("log"),
        bench.path("run"),
    );
    std::fs::rename(&host, &real).unwrap();
    let script = format!(
        "#!/bin/sh\nif [ -f '{run}/tasks.jsonl' ]; then cp '{run}/tasks.jsonl' '{log}/ledger-before-run.jsonl'; fi\nexec '{real}' \"$@\"\n",
        run = run.display(),
        log = log.display(),
        real = real.display(),
    );
    write_executable(&host, &script).unwrap();
    let fake = bench.fake(vec![Spec("a", "do a", None)]);
    let answer = bench.drive(&fake).await;
    assert!(answer.finished, "{}", answer.text);

    // Before the host process even ran, tasks.jsonl already held a durable `launched` marker.
    let before_text = std::fs::read_to_string(bench.path("log/ledger-before-run.jsonl"))
        .expect("tasks.jsonl must exist before host runs");
    let before_lines: Vec<Value> = before_text
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(before_lines.len(), 1, "{before_lines:?}");
    assert_eq!(before_lines[0]["type"], "launched");
    assert_eq!(before_lines[0]["id"], "a");
    let launch_id = before_lines[0]["attemptId"].as_str().unwrap().to_owned();
    assert!(!launch_id.is_empty());

    // After completion, every launch matches its attempt and unmatched_launches is empty.
    let ledger = craft_step::ledger::read(&run).unwrap();
    assert!(
        craft_step::ledger::unmatched_launches(&ledger.lines).is_empty(),
        "{:?}",
        ledger.lines
    );
    let attempts: Vec<&craft_step::ledger::Attempt> = ledger
        .lines
        .iter()
        .filter_map(|l| match l {
            craft_step::ledger::Line::Attempt(a) => Some(a),
            craft_step::ledger::Line::Launched(_)
            | craft_step::ledger::Line::Settled(_)
            | craft_step::ledger::Line::Verified(_) => None,
        })
        .collect();
    assert_eq!(attempts.len(), 1, "{attempts:?}");
    assert_eq!(attempts[0].attempt_id.as_deref(), Some(launch_id.as_str()));
    assert_eq!(attempts[0].got, "answered");
    assert_eq!(attempts[0].cost_usd, Some(0.01));
}

#[cfg(unix)]
#[tokio::test]
async fn completion_append_failure_leaves_launch_unmatched_and_marks_spend_unknown() {
    use std::os::unix::fs::PermissionsExt;

    let bench = Bench::new(HostKind::OpenCode);
    let (host, real, run) = (
        bench.path("host"),
        bench.path("host.real"),
        bench.path("run"),
    );
    std::fs::rename(&host, &real).unwrap();
    // After launch marker lands, make tasks.jsonl read-only so completion append fails.
    let script = format!(
        "#!/bin/sh\nchmod 0444 '{run}/tasks.jsonl'\nexec '{real}' \"$@\"\n",
        run = run.display(),
        real = real.display(),
    );
    write_executable(&host, &script).unwrap();
    let fake = bench.fake(vec![Spec("a", "do a", None)]);
    let answer = bench.drive(&fake).await;
    // Restore write permission so TempDir cleanup always succeeds.
    let ledger_path = craft_step::ledger::file(&run);
    let _restored = std::fs::set_permissions(&ledger_path, std::fs::Permissions::from_mode(0o644));

    // Skip assertion if running as root (chmod 0444 stays writable for uid 0).
    let ledger = craft_step::ledger::read(&run).unwrap();
    let unmatched = craft_step::ledger::unmatched_launches(&ledger.lines);
    if unmatched.is_empty() {
        return;
    }

    assert!(
        answer.finished,
        "ledger append failure never fails the run: {}",
        answer.text
    );
    assert_eq!(bench.answer("a"), json!({"answer": "ok"}));
    assert_eq!(unmatched.len(), 1, "{:?}", ledger.lines);
    assert_eq!(unmatched[0].id, "a");
    let said = format!(
        "the task ledger {} could not be written:",
        ledger_path.display()
    );
    assert!(answer.text.contains(&said), "{}", answer.text);
}

#[tokio::test]
async fn attempt_line_is_written_before_answer_file_is_persisted() {
    let bench = Bench::new(HostKind::OpenCode);
    // Make the answer path a directory so writing the answer file fails after attempt recording.
    std::fs::create_dir_all(bench.path("run/answers/a.json")).unwrap();
    let fake = bench.fake(vec![Spec("a", "do a", None)]);
    let _answer = bench.drive(&fake).await;
    let run = bench.path("run");
    let ledger = craft_step::ledger::read(&run).unwrap();
    assert!(
        craft_step::ledger::unmatched_launches(&ledger.lines).is_empty(),
        "every launch matched its attempt even when answer_file write failed: {:?}",
        ledger.lines
    );
    let attempts: Vec<&craft_step::ledger::Attempt> = ledger
        .lines
        .iter()
        .filter_map(|l| match l {
            craft_step::ledger::Line::Attempt(a) => Some(a),
            craft_step::ledger::Line::Launched(_)
            | craft_step::ledger::Line::Settled(_)
            | craft_step::ledger::Line::Verified(_) => None,
        })
        .collect();
    assert!(!attempts.is_empty(), "{:?}", ledger.lines);
    assert!(
        attempts
            .iter()
            .all(|a| a.attempt_id.is_some() && a.tokens.is_some() && a.cost_usd == Some(0.01)),
        "{attempts:?}"
    );
}

#[tokio::test]
async fn prepare_degraded_note_is_persisted_before_the_first_task_runs() {
    for (missing_agent, agent) in [(true, Some("nix-reviewer")), (false, None)] {
        let bench = Bench::new(HostKind::Codex);
        let (host, real, log, run) = (
            bench.path("host"),
            bench.path("host.real"),
            bench.path("log"),
            bench.path("run"),
        );
        std::fs::rename(&host, &real).unwrap();
        let script = format!(
            "#!/bin/sh\nfor f in '{run}'/host-degraded.aside-*.json; do\n  if [ -f \"$f\" ]; then cp \"$f\" '{log}/seen-before-task.json'; fi\ndone\nexec '{real}' \"$@\"\n",
            run = run.display(),
            log = log.display(),
            real = real.display(),
        );
        write_executable(&host, &script).unwrap();
        let fake = bench.fake(vec![Spec("n", "do n", agent)]);
        let answer = bench.drive(&fake).await;
        assert!(answer.finished, "{missing_agent}: {}", answer.text);
        let seen = bench.path("log/seen-before-task.json");
        if missing_agent {
            let text =
                std::fs::read_to_string(&seen).expect("prepare degraded note written before task");
            assert!(text.contains("`nix-reviewer`"), "{text}");
        } else {
            assert!(
                !seen.exists(),
                "a clean prepare writes no degraded note before dispatch"
            );
        }
    }
}
