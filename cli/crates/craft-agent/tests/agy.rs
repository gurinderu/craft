//! Antigravity's headless wire, with no account or network.

mod common;
#[path = "agy/fixture.rs"]
mod fixture;

use std::path::Path;

use craft_agent::{AgentBackend, AgentError, Spent, Usage};
use fixture::{GOOD, host, request};
use serde_json::{Value, json};

#[tokio::test]
async fn agy_sends_one_turn_with_the_schema_and_counts_only_the_final_usage() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let probe = r#"cat > stdin
printf '%s\n' "$@" > argv
while [ $# -gt 0 ]; do
  case "$1" in --json-schema) cp "$2" schema;; esac
  shift
done
echo '{"event":"init","init":{"permission_mode":"request-review"}}'
echo '{"event":"step_update","step_update":{"usage":{"input_tokens":23},"text_delta":"permission denied"}}'
echo 'working in shallow checkout' >&2"#;
    let agy = host(dir, &format!("{probe}\necho '{GOOD}'"));
    let req = request(dir);
    let reply = agy.run(&req).await.unwrap();
    assert_eq!(reply.structured, Some(json!({"a":"ok"})));
    assert_eq!(
        reply.usage,
        Some(Usage {
            input: 2302,
            output: 657,
            cache_read: 8113,
            cache_write: 0
        })
    );
    assert_eq!(reply.cost_usd, None);
    let read = |f: &str| std::fs::read_to_string(dir.join(f)).unwrap();
    let value = |f: &str| serde_json::from_str::<Value>(&read(f)).unwrap();
    assert_eq!(
        value("stdin"),
        json!({"event":"user","message":{"content":req.prompt}})
    );
    assert_eq!(Some(value("schema")), req.schema);
    let flags = read("argv");
    let flag = |name| flags.lines().skip_while(|l| *l != name).nth(1).unwrap();
    assert_eq!(flag("--input-format"), "stream-json");
    assert_eq!(flag("--output-format"), "stream-json");
    assert_eq!(flag("--model"), "gemini-test");
    assert_eq!(Path::new(flag("--add-dir")), agy.skills);
    assert!(!Path::new(flag("--json-schema")).exists());
    check_permissions(&flags);
}

#[expect(
    clippy::unwrap_used,
    reason = "missing or invalid settings fail the test"
)]
fn check_permissions(flags: &str) {
    assert!(flags.lines().any(|a| a == "--sandbox"));
    assert!(flags.lines().any(|a| a == "--disable-slash-commands"));
    assert!(
        !flags
            .lines()
            .any(|a| matches!(a, "-p" | "--mode" | "--dangerously-skip-permissions"))
    );
    let mut args = flags.lines().skip_while(|a| *a != "--settings");
    let mut settings: Value = serde_json::from_str(args.nth(1).unwrap()).unwrap();
    assert!(!args.any(|a| a == "--settings"));
    if let Some(deny) = settings
        .pointer_mut("/permissions/deny")
        .and_then(Value::as_array_mut)
    {
        deny.sort_unstable_by(|a, b| a.as_str().cmp(&b.as_str()));
    }
    assert_eq!(
        settings,
        json!({
            "agentMode": "",
            "toolPermission": "request-review",
            "allowNonWorkspaceAccess": false,
            "permissions": {"deny": [
                "download_url(*)", "execute_url(*)", "mcp(*)", "read_url(*)",
                "unsandboxed(*)", "write_file(*)"
            ]}
        })
    );
}

#[tokio::test]
async fn agy_rejects_bad_streams_and_refusals_even_with_a_plausible_answer() {
    let tmp = tempfile::tempdir().unwrap();
    for bad in [
        "echo 'Soft-denied read_file' >&2",
        "echo 'requires approval' >&2",
        "echo 'Tool run_command was not permitted' >&2",
        r#"echo '{"event":"init","init":{"permission_mode":"always-proceed"}}'"#,
        r#"echo '{"event":"step_update","step_update":{"tool_info":{"error":{"type":"denied"}}}}'"#,
        "echo broken",
        "echo '{\"event\":\"step_update\"}'",
        &format!("echo '{GOOD}'"),
    ] {
        let agy = host(tmp.path(), &format!("{bad}\necho '{GOOD}'"));
        let result = agy.run(&request(tmp.path())).await;
        assert!(
            matches!(result, Err(AgentError::NoAnswer { .. })),
            "{bad}: {result:?}"
        );
        assert_eq!(Spent::of(&result).usage.unwrap().total(), Some(11072));
    }
    for late in [
        "{\"event\":\"init\"}",
        "{\"event\":\"step_update\",\"step_update\":{}}",
    ] {
        let agy = host(tmp.path(), &format!("echo '{GOOD}'\necho '{late}'"));
        assert!(matches!(
            agy.run(&request(tmp.path())).await,
            Err(AgentError::NoAnswer { .. })
        ));
    }
    for invalid in [
        GOOD.replace("SUCCESS", "ERROR"),
        GOOD.replace("structured_output", "response"),
        GOOD.replace(r#"{"a":"ok"}"#, "[]"),
        GOOD.replace("status", "missing"),
        GOOD.replace("\"SUCCESS\"", "\"SUCCESS\",\"error\":\"failed\""),
    ] {
        let agy = host(tmp.path(), &format!("echo '{invalid}'"));
        assert!(agy.run(&request(tmp.path())).await.is_err(), "{invalid}");
    }
}

#[tokio::test]
async fn agy_probes_require_an_answer_without_a_schema() {
    let tmp = tempfile::tempdir().unwrap();
    let mut req = request(tmp.path());
    req.schema = None;
    for response in ["OK", "  "] {
        let result =
            json!({"event":"result","result":{"status":"SUCCESS","response":response,"error":""}});
        let agy = host(
            tmp.path(),
            &format!("printf '%s\\n' \"$@\" > argv\necho '{result}'"),
        );
        assert_eq!(agy.run(&req).await.is_ok(), response == "OK");
        let flags = std::fs::read_to_string(tmp.path().join("argv")).unwrap();
        assert!(!flags.lines().any(|a| a == "--json-schema"));
        check_permissions(&flags);
    }
}

#[tokio::test]
async fn agy_rejects_failed_processes_and_unknown_spend_stays_unknown() {
    let tmp = tempfile::tempdir().unwrap();
    let req = request(tmp.path());
    let agy = host(tmp.path(), &format!("echo '{GOOD}'\nexit 1"));
    assert!(matches!(agy.run(&req).await, Err(AgentError::Quit { .. })));
    for wrong in [
        GOOD.replace("8113", "20000"),
        GOOD.replace("11072", "1"),
        GOOD.replace("usage", "other"),
    ] {
        let agy = host(tmp.path(), &format!("echo '{wrong}'"));
        let reply = agy.run(&req).await.unwrap();
        assert_eq!(reply.structured, Some(json!({"a":"ok"})), "{wrong}");
        assert_eq!(reply.usage, None, "{wrong}");
    }
}

#[tokio::test]
async fn agy_distinguishes_omitted_usage_counts_from_invalid_ones() {
    let tmp = tempfile::tempdir().unwrap();
    let req = request(tmp.path());
    let mut event: Value = serde_json::from_str(GOOD).unwrap();
    let known = |input, cache_read| {
        Some(Usage {
            input,
            output: 1,
            cache_read,
            cache_write: 0,
        })
    };
    for (field, value, expected) in [
        ("total_tokens", json!(8), known(7, 0)),
        ("cache_read_tokens", json!(2), known(5, 2)),
        ("input_tokens", json!("7"), None),
        ("output_tokens", json!("1"), None),
        ("cache_read_tokens", json!("2"), None),
        ("total_tokens", json!("8"), None),
        ("input_tokens", json!(u64::MAX), None),
    ] {
        event["result"]["usage"] = json!({"input_tokens":7,"output_tokens":1});
        event["result"]["usage"][field] = value;
        let agy = host(tmp.path(), &format!("echo '{event}'"));
        let reply = agy.run(&req).await.unwrap();
        assert_eq!(reply.structured, Some(json!({"a":"ok"})), "{event}");
        assert_eq!(reply.usage, expected, "{event}");
        assert_eq!(reply.cost_usd, None, "{event}");
    }
}

async fn check_schema_cleanup(cancel: bool) -> std::io::Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    let agy = host(
        dir,
        r#"while [ "$1" != --json-schema ]; do shift || exit 1; done
printf '%s' "$2" > path.tmp && mv path.tmp ready
exec sleep 60"#,
    );
    let req = request(dir);
    let mut run = Box::pin(agy.run(&req));
    let ready = dir.join("ready");
    // Keep virtual time from advancing until the real child publishes the path.
    while !ready.try_exists()? {
        tokio::select! {
            result = &mut run => return Err(std::io::Error::other(format!("early exit: {result:?}"))),
            () = tokio::task::yield_now() => {}
        }
    }
    let path = std::fs::read_to_string(ready)?;
    let schema = Path::new(&path);
    assert!(schema.is_file(), "missing live schema: {path}");
    if cancel {
        drop(run);
    } else {
        assert!(matches!(run.await, Err(AgentError::TimedOut(_))));
    }
    assert!(!schema.try_exists()?, "leaked schema: {path}");
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn agy_removes_the_schema_on_timeout() {
    check_schema_cleanup(false).await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn agy_removes_the_schema_on_cancellation() {
    check_schema_cleanup(true).await.unwrap();
}
