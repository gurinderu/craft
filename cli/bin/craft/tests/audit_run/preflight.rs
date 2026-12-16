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

#[expect(clippy::unwrap_used, reason = "fixture failures must fail the test")]
fn agy_first_task(b: &Bench, error: &str, stderr: &str) -> std::process::Output {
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
  exit 1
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
        .env("FIRST", agy_failure(error))
        .env("DIAGNOSTIC", stderr)
        .env("CRAFT_PACE_BACKOFF_MS", "1")
        .args(["--no-recall", "--no-dimensions"])
        .output()
        .unwrap()
}

fn agy_failure(error: &str) -> String {
    serde_json::json!({"event":"result","result":{"status":"ERROR","error":error}}).to_string()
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
