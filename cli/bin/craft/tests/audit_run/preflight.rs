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
  *) echo '"probe"' >> "$FIXTURE/calls"; printf '%s\n' "$NOTICE" >&2; printf '%s\n' "$PROBE"
     case "$PROBE" in *'"status":"ERROR"'*) exit 1;; esac;;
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

#[expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "a malformed event or missing state field must fail the probe"
)]
fn private_probe(stream: &str, notice: &str, reason: &str) {
    let b = Bench::new();
    let out = agy_probe(&b, stream, notice);
    b.expect(&out, 1);
    let events = String::from_utf8_lossy(&out.stderr);
    assert!(!events.contains("private-marker"));
    let warning = "could not be checked before its first task";
    for (kind, field) in [("log", "line"), ("degraded", "note")] {
        assert!(
            events.lines().any(|line| {
                let event: serde_json::Value = serde_json::from_str(line).unwrap();
                event["type"] == kind
                    && event[field]
                        .as_str()
                        .is_some_and(|s| s.contains(warning) && s.contains(reason))
            }),
            "{kind}: {events}"
        );
    }
    assert!(!stdout(&out).contains("private-marker"));
    assert_eq!(b.calls(), ["probe", "task"]);
    let state = read(&b.path("run/state.json"));
    assert!(state["degraded"].to_string().contains(warning));
    assert!(state["degraded"].to_string().contains(reason));
    assert!(!state.to_string().contains("private-marker"));
}

const FAILED: &str = r#"{"event":"result","result":{"status":"ERROR"}}"#;
const NOTICE: &str = "Tool requires approval for private-marker";

fn assert_marker_absent(b: &Bench, out: &std::process::Output) {
    assert!(!stdout(out).contains("private-marker"));
    assert!(!String::from_utf8_lossy(&out.stderr).contains("private-marker"));
    assert!(
        !read(&b.path("run/state.json"))
            .to_string()
            .contains("private-marker")
    );
}

#[test]
fn agy_permission_warning_does_not_publish_the_original_notice() {
    for stream in [OK, FAILED] {
        private_probe(stream, NOTICE, "Tool requires approval");
    }
    let targeted = "403 Permission denied for private-marker";
    private_probe(FAILED, targeted, "Tool requires approval");
    private_probe(&agy_failure(targeted), "", "Tool requires approval");
}

#[test]
fn agy_standalone_permission_denied_stops_the_probe_on_either_channel() {
    for line in [
        "403 Permission denied",
        "403 Forbidden on all requests",
        "403 Access denied while processing requests",
    ] {
        for (error, stderr) in [(line, NOTICE), (NOTICE, line)] {
            let b = Bench::new();
            let out = agy_probe(&b, &agy_failure(error), stderr);
            b.expect(&out, 1);
            let said = stdout(&out);
            assert_eq!(b.calls(), ["probe"], "{error} / {stderr}: {said}");
            assert!(
                said.contains("refused before any task ran") && said.contains(line),
                "{said}"
            );
            assert_marker_absent(&b, &out);
        }
    }
}

#[test]
fn agy_a_proxy_page_and_a_private_notice_cannot_supply_a_balance_refusal() {
    let page = r#"{"event":"result","result":{"status":"ERROR","error":"403 Forbidden <body>private-marker</body>"}}"#;
    private_probe(
        page,
        &format!("{NOTICE}; Insufficient Balance"),
        "a proxy returned a page",
    );
}

#[test]
fn agy_a_separate_balance_refusal_survives_notice_redaction() {
    let b = Bench::new();
    let out = agy_probe(&b, FAILED, &format!("{NOTICE}\n402 Payment Required"));
    b.expect(&out, 1);
    assert_eq!(b.calls(), ["probe"]);
    assert!(stdout(&out).contains("balance or quota: 402 Payment Required"));
    assert_marker_absent(&b, &out);
}

fn agy_first_task(b: &Bench, error: &str, stderr: &str) -> std::process::Output {
    agy_task_stream(b, &agy_failure(error), stderr, 1)
}

#[expect(clippy::unwrap_used, reason = "fixture failures must fail the test")]
fn agy_task_stream(b: &Bench, stream: &str, stderr: &str, exit: u8) -> std::process::Output {
    crate::common::write_executable(
        &b.path("host"),
        r#"#!/bin/sh
case " $* " in
  *" --json-schema "*) ;;
  *) cat > /dev/null; printf '%s\n' "$PROBE"; exit 0;;
esac
if mkdir "$FIXTURE/first" 2>/dev/null; then
  cat > /dev/null
  printf '%s\n' "$FIRST"
  printf '%s\n' "$DIAGNOSTIC" >&2
  exit "$FIRST_EXIT"
fi
exec node "$FIXTURE/host.mjs" "$@"
"#,
    )
    .unwrap();
    b.preflighted("agy", "ok")
        .arg("--cwd")
        .arg(b.path("repo"))
        .arg("--run-dir")
        .arg(b.path("run"))
        .env_remove("CRAFT_AGY_MODELS")
        .env("PROBE", OK)
        .env("FIRST", stream)
        .env("FIRST_EXIT", exit.to_string())
        .env("DIAGNOSTIC", stderr)
        .env("CRAFT_PACE_BACKOFF_MS", "1")
        .args(["--no-recall", "--no-dimensions"])
        .output()
        .unwrap()
}

fn agy_failure(error: &str) -> String {
    serde_json::json!({"event":"result","result":{"status":"ERROR","error":error}}).to_string()
}

#[test]
fn agy_failed_task_records_usage_once_without_a_price() {
    let stream = serde_json::json!({"event":"result","result":{
        "status":"ERROR","error":"402 Payment Required","usage":{
            "input_tokens":100,"cache_read_tokens":37,"output_tokens":19,
            "thinking_tokens":8,"total_tokens":119
        }
    }});
    for exit in [0, 1] {
        let b = Bench::new();
        let out = agy_task_stream(&b, &stream.to_string(), "", exit);
        b.expect(&out, 1);
        let ledger = std::fs::read_to_string(b.path("run/tasks.jsonl")).unwrap();
        let mut attempts = ledger
            .lines()
            .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
            .filter(|e| e["type"] == "attempt");
        let attempt = attempts.next().unwrap();
        assert!(attempts.next().is_none(), "{ledger}");
        assert_eq!(attempt["backend"], "agy");
        assert_eq!(attempt["got"], "limit");
        assert_eq!(
            attempt["tokens"],
            serde_json::json!({"input":100,"output":19,"cacheRead":37,"cacheWrite":0,"total":156})
        );
        assert_eq!(attempt.get("costUsd"), Some(&serde_json::Value::Null));
    }
}

#[test]
fn agy_only_host_errors_stop_a_probe_or_task_for_login_or_usage() {
    for (signal, cause) in [
        ("Authentication required", "login"),
        ("Weekly limit reached", "limit"),
    ] {
        let prose = format!("private-marker {signal}");
        let step = serde_json::json!({"event":"step_update","step_update":{
            "text_delta":prose,"tool_info":{"output":prose,"error":{"message":prose}}
        }});
        let error = "peer disconnected";
        let result = serde_json::json!({"event":"result","result":{
            "status":"ERROR","response":prose,"error":error
        }});
        let stream = format!("{step}\n{result}");
        private_probe(&stream, "", error);

        let b = Bench::new();
        let out = agy_probe(&b, &agy_failure(signal), "");
        b.expect(&out, 1);
        assert_eq!(b.calls(), ["probe"]);
        assert!(stdout(&out).contains(signal), "{}", stdout(&out));

        for (first, got, code) in [(&stream, "unanswered", 0), (&agy_failure(signal), cause, 1)] {
            let b = Bench::new();
            let out = agy_task_stream(&b, first, "", 1);
            b.expect(&out, code);
            assert_marker_absent(&b, &out);
            let ledger = std::fs::read_to_string(b.path("run/tasks.jsonl")).unwrap();
            let attempt = ledger
                .lines()
                .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
                .find(|e| e["type"] == "attempt")
                .unwrap();
            assert_eq!(attempt["got"], got, "{signal}: {ledger}");
        }
    }
}

const HTTP_RATE: &str = "HTTP 429 Too Many Requests\r\n\r\n<html>private-marker</html>";
const HTTP_LOGIN: &str = "HTTP 403 Forbidden: Authentication required\n<html>private-marker</html>";
const COMMENTED: &str = "<html>private-marker</html><!-- gateway -->\n402 Payment Required";

#[test]
fn agy_proxy_pages_neither_stop_nor_pace_a_task_or_disclose_the_body() {
    for (error, stderr) in [
        (HTTP_RATE, ""),
        ("", HTTP_RATE),
        (HTTP_LOGIN, ""),
        ("", HTTP_LOGIN),
        ("429: <body>private-marker</body>", ""),
        (
            "403 Request Blocked\r\n<body>Insufficient Balance private-marker</body>",
            "",
        ),
        (
            "502 Bad Gateway <html>Authentication required private-marker</html>",
            "",
        ),
        (
            "upstream failure",
            "429 Too Many Requests: <body>private-marker</body>",
        ),
        (
            "",
            "402 Payment Required <html>Insufficient Balance private-marker</html>",
        ),
    ] {
        let b = Bench::new();
        let out = agy_first_task(&b, error, stderr);
        let events = String::from_utf8_lossy(&out.stderr);
        let ledger = std::fs::read_to_string(b.path("run/tasks.jsonl")).unwrap();
        let first = ledger
            .lines()
            .map(|s| serde_json::from_str::<serde_json::Value>(s).unwrap())
            .find(|e| e["type"] == "attempt")
            .unwrap();
        assert_eq!(first["got"], "unanswered", "{error} {stderr}");
        assert!(!events.contains("its next task starts in"));
        assert_marker_absent(&b, &out);
        assert!(!ledger.contains("private-marker"));
        b.expect(&out, 0);
    }
}

#[test]
fn agy_only_approval_outside_a_proxy_page_invalidates_a_successful_probe() {
    let page = format!("<html>\n<body>\n{NOTICE}\n</body>\n</html>");
    let b = Bench::new();
    let out = agy_probe(&b, OK, &page);
    b.expect(&out, 1);
    assert_eq!(b.calls(), ["probe", "task"]);
    assert!(stdout(&out).contains("balance or quota: 402 Payment Required"));
    assert_marker_absent(&b, &out);
    let events = String::from_utf8_lossy(&out.stderr);
    assert!(
        events.contains("preflight: agy's own model answers"),
        "{events}"
    );
    assert!(!events.contains("could not be checked"));
    let state = read(&b.path("run/state.json"));
    assert!(!state.to_string().contains("could not be checked"));

    for outside in [format!("{NOTICE}\n{page}"), format!("{page}\n{NOTICE}")] {
        private_probe(OK, &outside, "Tool requires approval");
    }
}

#[test]
fn agy_stderr_and_result_pages_do_not_supply_a_probe_refusal() {
    for page in [
        HTTP_RATE,
        HTTP_LOGIN,
        "403 Request Blocked\n<body>Insufficient Balance private-marker</body>",
        "502 Bad Gateway <html>Authentication required private-marker</html>",
        "429: <body>private-marker</body>",
        "402: <body>Tool requires approval\nInsufficient Balance private-marker\n</body>",
        "loading\nHTTP/1.1 403 Forbidden\r\n\r\n<html>Tool requires approval\n402 Payment Required private-marker\n</html>",
    ] {
        private_probe(FAILED, page, "a proxy returned a page");
        private_probe(&agy_failure(page), "", "a proxy returned a page");
    }
}

#[expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "malformed events must fail the test"
)]
fn has_event(out: &std::process::Output, kind: &str, field: &str, reason: &str) -> bool {
    String::from_utf8_lossy(&out.stderr).lines().any(|line| {
        let e: serde_json::Value = serde_json::from_str(line).unwrap();
        e["type"] == kind && e[field].as_str().is_some_and(|s| s.contains(reason))
    })
}

#[test]
fn agy_only_a_rate_line_outside_the_page_counts_at_preflight() {
    // The page has its own status so a preceding 429 cannot be its header.
    let body = "HTTP 502 Bad Gateway\n\n<html>\nprivate-marker";
    let page = format!("{body}\n</html>");
    for rate in ["429 Too Many Requests", "429"] {
        for (stderr, outside) in [
            (format!("{body}\n{rate}\n</html>"), false),
            (format!("{rate}\n{page}"), true),
            (format!("{page}\n{rate}"), true),
        ] {
            let b = Bench::new();
            let out = agy_probe(&b, FAILED, &stderr);
            b.expect(&out, 1);
            assert_marker_absent(&b, &out);
            assert_eq!(b.calls(), ["probe", "task"]);
            let cause =
                format!("preflight: agy's own model — refused for the request rate ({rate})");
            assert_eq!(has_event(&out, "log", "line", &cause), outside, "{stderr}");
            assert_eq!(has_event(&out, "degraded", "note", "preflight:"), !outside);
            let state = read(&b.path("run/state.json"));
            let notes = state["degraded"].to_string();
            assert_eq!(notes.contains("preflight:"), !outside, "{notes}");
            if !outside {
                let page_reason = "a proxy returned a page";
                assert!(has_event(&out, "degraded", "note", page_reason));
                assert!(has_event(&out, "log", "line", "could not be checked"));
                assert!(notes.contains(page_reason));
            }
            assert_eq!(state["stopped"]["cause"], "limit");
            assert!(
                state["stopped"]["text"]
                    .to_string()
                    .contains("402 Payment Required")
            );
            assert_eq!(agy_attempts(&b), ["limit"]);
        }
    }
}

#[expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "malformed attempts must fail the test"
)]
fn agy_attempts(b: &Bench) -> Vec<String> {
    let ledger = std::fs::read_to_string(b.path("run/tasks.jsonl")).unwrap();
    assert!(!ledger.contains("private-marker"));
    ledger
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
        .filter(|e| e["type"] == "attempt")
        .map(|e| e["got"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn agy_stderr_login_beside_a_notice_stops_the_probe_or_the_first_task() {
    for line in [
        "Authentication required",
        "authentication failed or timed out",
    ] {
        let embedded = format!("{NOTICE}; {line}");
        private_probe(FAILED, &embedded, "Tool requires approval");
        let b = Bench::new();
        let out = agy_task_stream(&b, FAILED, &embedded, 1);
        b.expect(&out, 0);
        assert_marker_absent(&b, &out);
        assert_eq!(agy_attempts(&b).first().unwrap(), "unanswered");

        let login = format!("agy is not logged in ({line})");
        for stderr in [format!("{NOTICE}\n{line}"), format!("{line}\n{NOTICE}")] {
            let b = Bench::new();
            let out = agy_probe(&b, FAILED, &stderr);
            b.expect(&out, 1);
            assert_marker_absent(&b, &out);
            assert_eq!(b.calls(), ["probe"]);
            let said = stdout(&out);
            assert!(
                said.contains(&format!("refused before any task ran: {login}")),
                "{said}"
            );

            let b = Bench::new();
            let out = agy_task_stream(&b, FAILED, &stderr, 1);
            b.expect(&out, 1);
            assert_marker_absent(&b, &out);
            assert!(has_event(
                &out,
                "log",
                "line",
                "preflight: agy's own model answers"
            ));
            let diagnostic = stderr
                .replace(NOTICE, "Tool requires approval")
                .replace('\n', " ");
            assert!(has_event(&out, "task_failed", "reason", &diagnostic));
            assert_eq!(agy_attempts(&b), ["login"]);
            assert!(stdout(&out).contains(&login), "{}", stdout(&out));
        }
    }
}

#[test]
fn agy_independent_refusals_survive_a_proxy_page_on_either_channel() {
    let page = "403: <body>Tool requires approval\nInsufficient Balance private-marker\n</body>";
    for (message, stderr) in [
        (COMMENTED.to_owned(), String::new()),
        (String::new(), COMMENTED.to_owned()),
        (page.to_owned(), "402".to_owned()),
        ("402".to_owned(), page.to_owned()),
        (format!("{page}\n402"), String::new()),
        (String::new(), format!("402\n{page}")),
    ] {
        let b = Bench::new();
        let out = agy_probe(&b, &agy_failure(&message), &stderr);
        b.expect(&out, 1);
        assert_eq!(b.calls(), ["probe"]);
        assert!(stdout(&out).contains("balance or quota: 402"));
        assert_marker_absent(&b, &out);
    }
}

#[test]
fn agy_a_task_keeps_the_balance_refusal_after_a_page_and_trailing_comment() {
    for (error, stderr) in [(COMMENTED, ""), ("", COMMENTED)] {
        let b = Bench::new();
        let out = agy_first_task(&b, error, stderr);
        b.expect(&out, 1);
        assert!(stdout(&out).contains("balance or quota: 402 Payment Required"));
        assert_marker_absent(&b, &out);
        assert_eq!(read(&b.path("run/state.json"))["stopped"]["cause"], "limit");
        let ledger = std::fs::read_to_string(b.path("run/tasks.jsonl")).unwrap();
        assert!(!ledger.contains("private-marker"));
    }
}

#[test]
fn agy_independent_stderr_is_decisive_even_with_a_failed_result() {
    for message in ["", "upstream failure", "403: <body>private-marker</body>"] {
        for line in ["403 access denied", "Authentication required"] {
            let b = Bench::new();
            let out = agy_probe(&b, &agy_failure(message), line);
            b.expect(&out, 1);
            assert_eq!(b.calls(), ["probe"]);
            assert!(stdout(&out).contains(line), "{}", stdout(&out));
            assert!(!stdout(&out).contains("private-marker"));
        }
    }
    let b = Bench::new();
    let out = agy_first_task(
        &b,
        "429: <body>private-marker</body>",
        "402 Payment Required",
    );
    b.expect(&out, 1);
    assert!(stdout(&out).contains("balance or quota: 402 Payment Required"));
    assert!(!String::from_utf8_lossy(&out.stderr).contains("private-marker"));
    assert_eq!(read(&b.path("run/state.json"))["stopped"]["cause"], "limit");
}

#[test]
fn agy_rate_refusal_is_paced_and_the_same_task_is_asked_again() {
    for (error, stderr) in [
        ("429: slow down\n402 requests in the last minute", ""),
        (
            "403: <body>Tool requires approval\nInsufficient Balance private-marker\n</body>",
            "429: slow down",
        ),
        (
            "",
            "403: <body>Tool requires approval\nInsufficient Balance private-marker\n</body>\n429: slow down",
        ),
    ] {
        let b = Bench::new();
        let out = agy_first_task(&b, error, stderr);
        b.expect(&out, 0);
        assert!(!String::from_utf8_lossy(&out.stderr).contains("private-marker"));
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
}

/// Writes a valid clean lens answer to `run/answers/<id>.json` for either the first pending task
/// (`all == false`) or every pending task (`all == true`), mirroring what `host.mjs` produces.
#[cfg(target_os = "linux")]
const WRITE_PENDING_ANSWERS: &str = r"
import fs from 'node:fs';
const run = process.env.RUN_DIR;
const all = process.env.ANSWER_ALL === '1';
const state = JSON.parse(fs.readFileSync(run + '/state.json', 'utf8'));
fs.mkdirSync(run + '/answers', {recursive: true});
const pending = state.tasks.filter(t => t.state === 'pending');
const chosen = all ? pending : pending.slice(0, 1);
for (const task of chosen) {
  const kind = typeof task.kind === 'string' ? task : task.kind;
  const value = {lens: kind.lens, findings: []};
  if (task.rubricFiles) value.rubricRead = task.rubricFiles.map(p => { fs.readFileSync(p, 'utf8'); return p; });
  fs.writeFileSync(run + '/answers/' + task.id + '.json', JSON.stringify(value) + '\n');
}
fs.writeFileSync(process.env.FIXTURE + '/answered-ids.json', JSON.stringify(chosen.map(t => t.id)));
";

#[cfg(target_os = "linux")]
const AUDIT_CRASH_SHIM: &str = r#"#!/bin/sh
case " $* " in
  *" --output-schema "*)
    if [ "$CRASH_WINDOW" = "1" ]; then
      node "$FIXTURE/write-answers.mjs"
      echo $$ > "$FIXTURE/host-pid.tmp"
      mv "$FIXTURE/host-pid.tmp" "$FIXTURE/host-pid"
      touch "$FIXTURE/ready"
      exec sleep 30
    fi
    exec node "$FIXTURE/host.mjs" "$@"
    ;;
  *)
    cat > /dev/null
    echo '"probe"' >> "$FIXTURE/probes"
    if [ "$PROBE_FAIL" = "1" ]; then
      echo boom >&2
      exit 1
    fi
    out=""
    prev=""
    for arg in "$@"; do
      if [ "$prev" = "-o" ]; then out="$arg"; fi
      prev="$arg"
    done
    if [ -n "$out" ]; then printf 'OK\n' > "$out"; fi
    exit 0
    ;;
esac
"#;

#[cfg(target_os = "linux")]
#[expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "fixture failures must fail the owning test"
)]
fn start_audit_and_sigkill(b: &Bench, inconclusive: bool, answer_all: bool) -> Vec<String> {
    std::fs::write(b.path("write-answers.mjs"), WRITE_PENDING_ANSWERS).unwrap();
    crate::common::write_executable(&b.path("host"), AUDIT_CRASH_SHIM).unwrap();
    let mut child = b
        .preflighted("codex", "ok")
        .env("CRASH_WINDOW", "1")
        .env("PROBE_FAIL", if inconclusive { "1" } else { "0" })
        .env("ANSWER_ALL", if answer_all { "1" } else { "0" })
        .arg("--cwd")
        .arg(b.path("repo"))
        .arg("--run-dir")
        .arg(b.path("run"))
        .args(["--no-recall", "--no-dimensions"])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let bound = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while !b.path("ready").exists() && std::time::Instant::now() < bound {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(b.path("ready").exists(), "task never reached crash window");
    let kill = std::process::Command::new("kill")
        .args(["-KILL", &child.id().to_string()])
        .status()
        .unwrap();
    assert!(kill.success());
    let _status = child.wait().unwrap();
    if let Ok(pid) = std::fs::read_to_string(b.path("host-pid")) {
        let _reaped = std::process::Command::new("kill")
            .args(["-KILL", pid.trim()])
            .status();
    }
    let before_state = read(&b.path("run/state.json"));
    assert!(
        before_state["degraded"]
            .as_array()
            .is_none_or(Vec::is_empty),
        "submit must not have run before SIGKILL: {before_state}"
    );
    assert_eq!(
        craft_step::noted::left(&b.path("run")).is_some(),
        inconclusive
    );
    let answered_ids: Vec<String> =
        serde_json::from_value(read(&b.path("answered-ids.json"))).unwrap();
    assert_ne!(answered_ids, Vec::<String>::new());
    let _removed = std::fs::remove_file(b.path("probes"));
    answered_ids
}

#[cfg(target_os = "linux")]
#[expect(
    clippy::indexing_slicing,
    reason = "fixture failures must fail the owning test"
)]
fn assert_audit_resumed(b: &Bench, out: &std::process::Output, inconclusive: bool) {
    let warning = "preflight: Codex's own model could not be checked before its first task";
    let state = read(&b.path("run/state.json"));
    let degraded = state["degraded"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let said = stdout(out);
    assert_eq!(craft_step::noted::left(&b.path("run")), None);
    let matches = degraded
        .iter()
        .filter(|n| n.as_str().is_some_and(|s| s.contains(warning)))
        .count();
    assert_eq!(matches, usize::from(inconclusive), "{state}");
    assert_eq!(
        said.contains("Part of the audit ran weaker than asked:"),
        inconclusive,
        "{said}"
    );
    assert_eq!(said.contains(warning), inconclusive, "{said}");
    assert_eq!(
        has_event(out, "degraded", "note", warning),
        inconclusive,
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[cfg(target_os = "linux")]
#[expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "fixture failures must fail the owning test"
)]
fn audit_sigkill_resume(inconclusive: bool, answer_all: bool) {
    let b = Bench::new();
    let answered_ids = start_audit_and_sigkill(&b, inconclusive, answer_all);
    let out = b
        .preflighted("codex", "ok")
        .env("CRASH_WINDOW", "0")
        .env("PROBE_FAIL", "0")
        .arg("--run")
        .arg(b.path("run"))
        .output()
        .unwrap();
    b.expect(&out, 0);
    let probes_on_resume = std::fs::read_to_string(b.path("probes")).unwrap_or_default();
    assert_eq!(
        probes_on_resume.lines().count(),
        usize::from(!answer_all),
        "{probes_on_resume}"
    );
    let resumed_ids: Vec<String> = b
        .calls()
        .into_iter()
        .filter_map(|c| c["id"].as_str().map(str::to_owned))
        .collect();
    for id in &answered_ids {
        assert!(
            !resumed_ids.contains(id),
            "{id} should have been accepted from disk on resume: {resumed_ids:?}"
        );
    }
    assert_audit_resumed(&b, &out, inconclusive);
}

#[cfg(target_os = "linux")]
#[test]
fn audit_preflight_warning_survives_sigkill_when_resume_probe_succeeds() {
    audit_sigkill_resume(true, false);
}

#[cfg(target_os = "linux")]
#[test]
fn audit_preflight_warning_survives_sigkill_when_resume_finishes_without_reprobing() {
    audit_sigkill_resume(true, true);
}

#[cfg(target_os = "linux")]
#[test]
fn audit_clean_probe_produces_no_warning_across_sigkill_and_resume() {
    audit_sigkill_resume(false, false);
}
