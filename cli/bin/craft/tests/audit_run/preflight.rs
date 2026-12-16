//! An audit run asks its model before its first task, as every native run does by default (realm
//! @nick/craft, node #923): a model the host refuses stops it there, nothing dispatched.

use super::fixture::{Bench, read, stdout};

#[test]
fn an_audit_whose_model_the_host_refuses_stops_at_start_with_no_task() {
    let b = Bench::new();
    crate::common::write_executable(
        &b.path("host"),
        "#!/bin/sh\ncat > /dev/null\necho x >> \"$FIXTURE/calls\"\necho \"ERROR: The 'gpt-x' model is not supported when using Codex with a ChatGPT account.\" >&2\nexit 1\n",
    )
    .unwrap();
    let out = b
        .preflighted("codex", "ok")
        .arg("--cwd")
        .arg(b.path("repo"))
        .arg("--run-dir")
        .arg(b.path("run"))
        .output()
        .unwrap();
    b.expect(&out, 1);
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(
        said.contains("preflight: Codex's own model was refused before any task ran: ERROR: The 'gpt-x' model is not supported"),
        "{said}"
    );
    let calls = std::fs::read_to_string(b.path("calls")).unwrap();
    assert_eq!(calls.lines().count(), 1, "the probe alone ran");
}

// Synthetic streams for the driver's refusal and retry paths, not captured agy responses.
const BALANCE: &str =
    r#"{"event":"result","result":{"status":"ERROR","error":"402 Payment Required"}}"#;
const OK: &str = r#"{"event":"result","result":{"status":"SUCCESS","response":"OK"}}"#;

#[expect(clippy::unwrap_used, reason = "fixture failures must fail the test")]
fn agy_probe(b: &Bench, stream: &str, notice: &str) -> std::process::Output {
    crate::common::write_executable(
        &b.path("host"),
        r#"#!/bin/sh
cat > /dev/null
case " $* " in
  *" --json-schema "*) echo '"task"' >> "$FIXTURE/calls"; echo "$BALANCE"; exit 1;;
  *) echo '"probe"' >> "$FIXTURE/calls"; printf '%s\n' "$NOTICE" >&2; printf '%s\n' "$PROBE";;
esac
"#,
    )
    .unwrap();
    b.preflighted("agy", "ok")
        .env("PROBE", stream)
        .env("NOTICE", notice)
        .env("BALANCE", BALANCE)
        .env_remove("CRAFT_AGY_MODELS")
        .arg("--cwd")
        .arg(b.path("repo"))
        .arg("--run-dir")
        .arg(b.path("run"))
        .args(["--no-recall", "--no-dimensions"])
        .output()
        .unwrap()
}

#[test]
fn agy_balance_stops_at_the_probe_or_the_first_task_with_others_waiting() {
    for (stream, calls) in [(BALANCE, vec!["probe"]), (OK, vec!["probe", "task"])] {
        let b = Bench::new();
        let out = agy_probe(&b, stream, "");
        b.expect(&out, 1);
        let said = stdout(&out);
        assert!(
            said.contains("balance or quota: 402 Payment Required"),
            "{said}"
        );
        assert!(said.contains("To resume it:"), "{said}");
        assert!(!String::from_utf8_lossy(&out.stderr).contains("could not be checked"));
        assert_eq!(b.calls(), calls);
        let state = read(&b.path("run/state.json"));
        assert_eq!(state["stopped"]["cause"], "limit");
        assert!(state["tasks"].as_array().unwrap().len() > 1);
    }
}

#[test]
fn agy_unusable_success_leaves_the_probe_unchecked_and_dispatches_work() {
    let init = r#"{"event":"init","init":{"permission_mode":"always-proceed"}}"#;
    for (stream, reason) in [
        (
            r#"{"event":"result","result":{"status":"SUCCESS"}}"#.to_owned(),
            "agy gave no response",
        ),
        (OK.replace("OK", "  "), "agy gave no response"),
        (format!("not json\n{OK}"), "invalid agy event"),
        (format!("{init}\n{OK}"), "unexpected agy permission mode"),
    ] {
        let b = Bench::new();
        let out = agy_probe(&b, &stream, "");
        b.expect(&out, 1);
        let events = String::from_utf8_lossy(&out.stderr);
        assert!(
            events.lines().any(|line| {
                let event: serde_json::Value = serde_json::from_str(line).unwrap();
                event["type"] == "degraded"
                    && event["note"]
                        .as_str()
                        .is_some_and(|s| s.contains("could not be checked") && s.contains(reason))
            }),
            "{reason}: {events}"
        );
        assert_eq!(b.calls(), ["probe", "task"]);
    }
}

#[test]
fn agy_permission_warning_does_not_publish_the_original_notice() {
    let b = Bench::new();
    let out = agy_probe(&b, OK, "Tool requires approval for private-marker");
    b.expect(&out, 1);
    let events = String::from_utf8_lossy(&out.stderr);
    let warning = "could not be checked before its first task (Tool requires approval)";
    for (kind, field) in [("log", "line"), ("degraded", "note")] {
        assert!(
            events.lines().any(|line| {
                let event: serde_json::Value = serde_json::from_str(line).unwrap();
                event["type"] == kind && event[field].as_str().is_some_and(|s| s.contains(warning))
            }),
            "{kind}: {events}"
        );
    }
    assert!(!events.contains("private-marker"));
    assert!(!stdout(&out).contains("private-marker"));
    let state = read(&b.path("run/state.json"));
    assert!(state["degraded"].to_string().contains(warning));
    assert!(!state.to_string().contains("private-marker"));
}

#[test]
fn agy_rate_refusal_is_paced_and_the_same_task_is_asked_again() {
    let b = Bench::new();
    crate::common::write_executable(
        &b.path("host"),
        r#"#!/bin/sh
if mkdir "$FIXTURE/first" 2>/dev/null; then
  cat > /dev/null
  printf '%s\n' '{"event":"result","result":{"status":"ERROR","error":"429 Too Many Requests\n402 requests in the last minute"}}'
  exit 1
fi
exec node "$FIXTURE/host.mjs" "$@"
"#,
    )
    .unwrap();
    let out = b
        .new_run("agy", "ok")
        .env("CRAFT_PACE_BACKOFF_MS", "1")
        .args(["--no-recall", "--no-dimensions"])
        .output()
        .unwrap();
    b.expect(&out, 0);
    let ledger = std::fs::read_to_string(b.path("run/tasks.jsonl")).unwrap();
    let mut attempts = ledger
        .lines()
        .map(|s| serde_json::from_str::<serde_json::Value>(s).unwrap())
        .filter(|e| e["type"] == "attempt");
    let refused = attempts.next().unwrap();
    assert_eq!(refused["got"], "refused");
    assert!(refused["id"].is_string());
    let retried = attempts.next().unwrap();
    assert_eq!(retried["got"], "answered");
    assert_eq!(retried["id"], refused["id"]);
    assert_eq!(retried["id"], b.calls().first().unwrap()["id"]);
    assert!(String::from_utf8_lossy(&out.stderr).contains("its next task starts in"));
}
