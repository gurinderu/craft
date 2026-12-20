//! Antigravity's headless wire, with no account or network.

mod common;
#[path = "agy/fixture.rs"]
mod fixture;

use std::path::Path;
use std::time::Duration;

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
            input: 10415,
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
    for pointer in ["/permissions/allow", "/permissions/deny"] {
        if let Some(rules) = settings.pointer_mut(pointer).and_then(Value::as_array_mut) {
            rules.sort_unstable_by(|a, b| a.as_str().cmp(&b.as_str()));
        }
    }
    assert_eq!(
        settings,
        json!({
            "agentMode": "",
            "toolPermission": "request-review",
            "allowNonWorkspaceAccess": false,
            "permissions": {
                "allow": ["command(*)"],
                "deny": [
                    "download_url(*)", "execute_url(*)", "mcp(*)", "read_url(*)",
                    "unsandboxed(*)", "write_file(*)"
                ]
            }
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
        assert_eq!(Spent::of(&result).usage.unwrap().total(), Some(19185));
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
        GOOD.replace("8113", &u64::MAX.to_string()),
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
        ("cache_read_tokens", json!(2), known(7, 2)),
        ("cache_read_tokens", json!(20), known(7, 20)),
        ("cache_read_tokens", json!(u64::MAX), None),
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

#[cfg(unix)]
#[expect(
    clippy::unwrap_used,
    reason = "a missing pid file or surviving process fails the test"
)]
async fn assert_pid_dead(pid_file: &Path) {
    let raw: i32 = std::fs::read_to_string(pid_file)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    let pid = nix::unistd::Pid::from_raw(raw);
    tokio::time::timeout(Duration::from_secs(1), async {
        while nix::sys::signal::kill(pid, None).is_ok() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn agy_aborts_unauthenticated_login_prompt_even_when_sigterm_is_ignored() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let mut agy = host(
        dir,
        r#"trap '' TERM
while [ "$1" != --json-schema ]; do shift || exit 1; done
printf '%s' "$2" > schema_path
echo $$ > sh.pid
sleep 60 &
echo $! > sleep.pid
printf 'Authentication required. Please visit the URL to log in:\n  https://accounts.google.com/o/oauth2/auth?secret=oauth-token\n\nWaiting for authentication (timeout 60s)...\nOr, paste the authorization code here and press Enter: ' >&2
wait"#,
    );
    agy.timeout = Duration::from_secs(30);
    let reply = tokio::time::timeout(Duration::from_secs(3), agy.run(&request(dir)))
        .await
        .expect("unauthenticated agy must abort before timeout");
    let Err(AgentError::Quit {
        code,
        stderr,
        stdout,
        errors,
        ..
    }) = reply
    else {
        panic!("expected Quit on login prompt: {reply:?}");
    };
    assert_eq!(code, None);
    assert_eq!(
        stderr,
        "authentication required; run 'agy login' to sign in"
    );
    assert!(stdout.is_empty());
    assert!(errors.is_empty());
    assert!(!stderr.contains("accounts.google.com"));
    assert!(!stderr.contains("oauth-token"));
    let schema = std::fs::read_to_string(dir.join("schema_path")).unwrap();
    assert!(!Path::new(&schema).exists(), "leaked schema: {schema}");
    #[cfg(unix)]
    {
        assert_pid_dead(&dir.join("sh.pid")).await;
        assert_pid_dead(&dir.join("sleep.pid")).await;
    }
}

#[tokio::test]
async fn agy_aborts_on_login_prompt_variants_and_skips_proxy_pages() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let expected = "authentication required; run 'agy login' to sign in";
    for script in [
        "trap '' TERM\nprintf 'Waiting for authentication (timeout 60s)...\\n' >&2\nexec sleep 60",
        "trap '' TERM\nprintf '\\357\\273\\277Authentication required. Please visit the URL to log in:\\n' >&2\nexec sleep 60",
        "trap '' TERM\nprintf '\\n  \\r\\nAuthentication required. Please visit the URL to log in:\\n' >&2\nexec sleep 60",
        "trap '' TERM\nprintf 'Authentication required. Please visit the URL to log in:\\r' >&2\nexec sleep 60",
        "trap '' TERM\nprintf 'Auth' >&2; sleep 0.05; printf 'entication required. Please visit the URL to log in:\\n' >&2\nexec sleep 60",
    ] {
        let mut agy = host(dir, script);
        agy.timeout = Duration::from_secs(30);
        let reply = tokio::time::timeout(Duration::from_secs(3), agy.run(&request(dir)))
            .await
            .expect("login prompt variant must abort before timeout");
        assert!(
            matches!(&reply, Err(AgentError::Quit { stderr, stdout, errors, .. })
                if stderr == expected && stdout.is_empty() && errors.is_empty()),
            "{script}: {reply:?}"
        );
    }
    for diagnostic in [
        "<html>\nAuthentication required. Please visit the URL to log in:\n</html>",
        "403 <html>\nAuthentication required. Please visit the URL to log in:\n</html>",
        "<?xml version=\"1.0\"?>\nAuthentication required. Please visit the URL to log in:",
        "<!-- note -->\n<br>\nAuthentication required. Please visit the URL to log in:",
        "<script>\nAuthentication required. Please visit the URL to log in:\n</script>",
        "loading\rAuthentication required. Please visit the URL to log in:",
    ] {
        let agy = host(
            dir,
            &format!("printf '%s\\n' '{diagnostic}' >&2\necho '{GOOD}'"),
        );
        let reply = agy.run(&request(dir)).await.unwrap();
        assert_eq!(reply.structured, Some(json!({"a":"ok"})), "{diagnostic}");
    }
}

#[tokio::test]
async fn agy_does_not_abort_on_indented_approval_notices_or_chunked_paired_tags() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    for notice in [
        "Allow mcp-1.echo(\n  Authentication required. Please visit the URL to log in:\n)?",
        "Tool requires approval:\n  Authentication required. Please visit the URL to log in:",
    ] {
        let agy = host(
            dir,
            &format!("printf '%s\\n' '{notice}' >&2\necho '{GOOD}'"),
        );
        let reply = agy.run(&request(dir)).await;
        assert!(
            matches!(&reply, Err(AgentError::NoAnswer { stderr, stdout, .. })
                if stderr == "Tool requires approval" && stdout.is_empty()),
            "indented notice must stay approval refusal: {notice}: {reply:?}"
        );
        let agy = host(dir, &format!("printf '%s\\n' '{notice}' >&2\nexit 1"));
        let reply = agy.run(&request(dir)).await;
        assert!(
            matches!(&reply, Err(AgentError::Quit { code: Some(1), stderr, stdout, .. })
                if stderr == "Tool requires approval" && stdout.is_empty()),
            "indented notice on quit must stay approval refusal: {notice}: {reply:?}"
        );
    }
    let chunked = format!(
        "printf '<error>\\nAuthentication required. Please visit the URL to log in:\\n' >&2\n\
         sleep 0.1\n\
         printf '</error>\\n' >&2\n\
         echo '{GOOD}'"
    );
    let reply = host(dir, &chunked).run(&request(dir)).await.unwrap();
    assert_eq!(reply.structured, Some(json!({"a":"ok"})));
}

#[tokio::test]
async fn agy_vetoes_success_when_result_reports_denied_actions() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    for denied in [
        json!([{"action": "command", "display_name": "Bash"}]),
        json!({"action": "command"}),
    ] {
        let mut event: Value = serde_json::from_str(GOOD).unwrap();
        event["result"]["denied_actions"] = denied.clone();
        let agy = host(dir, &format!("echo '{event}'"));
        let reply = agy.run(&request(dir)).await;
        assert!(
            matches!(&reply, Err(AgentError::NoAnswer { stderr, stdout, .. })
                if stderr == "Tool requires approval" && stdout.is_empty()),
            "{denied}: {reply:?}"
        );
        assert_eq!(Spent::of(&reply).usage.unwrap().total(), Some(19185));
    }
    for empty in [json!(null), json!([])] {
        let mut event: Value = serde_json::from_str(GOOD).unwrap();
        event["result"]["denied_actions"] = empty.clone();
        let agy = host(dir, &format!("echo '{event}'"));
        let reply = agy.run(&request(dir)).await.unwrap();
        assert_eq!(reply.structured, Some(json!({"a":"ok"})), "{empty}");
    }
}

#[tokio::test]
async fn agy_redacts_jetski_auto_denied_stderr_on_success_and_quit() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let jetski = r#"jetski: no output produced — a tool required the "command" permission that headless mode cannot prompt for, so it was auto-denied. Add an allow-rule under permissions.allow in settings.json (e.g. command(<target>)). Alternatively, re-run with --dangerously-skip-permissions to auto-approve all tools."#;
    let agy = host(
        dir,
        &format!("printf '%s\\n' '{jetski}' >&2\necho '{GOOD}'"),
    );
    let reply = agy.run(&request(dir)).await;
    assert!(
        matches!(&reply, Err(AgentError::NoAnswer { stderr, stdout, .. })
            if stderr == "Tool requires approval" && stdout.is_empty()),
        "success veto: {reply:?}"
    );
    let agy = host(dir, &format!("printf '%s\\n' '{jetski}' >&2\nexit 1"));
    let reply = agy.run(&request(dir)).await;
    assert!(
        matches!(&reply, Err(AgentError::Quit { stderr, stdout, errors, .. })
            if stderr == "Tool requires approval" && stdout.is_empty() && errors.is_empty()),
        "quit redaction: {reply:?}"
    );
}

#[tokio::test]
async fn agy_accepts_recovered_missing_file_read_but_vetoes_denied_and_other_tool_errors() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let missing = json!({
        "event": "step_update",
        "step_update": {
            "state": "ERROR",
            "step_type": "tool",
            "tool_name": "read_file",
            "tool_info": {
                "name": "read_file",
                "parameters": {"Path": "/repo/nonexistent.txt"},
                "error": {"type": "TOOL_ERROR", "message": "file does not exist"}
            }
        }
    });
    let agy = host(dir, &format!("printf '%s\\n' '{missing}' '{GOOD}'"));
    let reply = agy.run(&request(dir)).await.unwrap();
    assert_eq!(reply.structured, Some(json!({"a":"ok"})));

    // Missing-file read followed by denied_actions or stderr approval notice still vetoes.
    let mut with_denied: Value = serde_json::from_str(GOOD).unwrap();
    with_denied["result"]["denied_actions"] = json!([{"action": "write_file"}]);
    let agy = host(dir, &format!("printf '%s\\n' '{missing}' '{with_denied}'"));
    assert!(matches!(
        agy.run(&request(dir)).await,
        Err(AgentError::NoAnswer { stderr, .. }) if stderr == "Tool requires approval"
    ));
    let agy = host(
        dir,
        &format!(
            "printf '%s\\n' 'Permission denied for read_file' >&2\nprintf '%s\\n' '{missing}' '{GOOD}'"
        ),
    );
    assert!(matches!(
        agy.run(&request(dir)).await,
        Err(AgentError::NoAnswer { stderr, stdout, .. })
            if stderr == "Tool requires approval" && stdout.is_empty()
    ));

    // Permission-denied read_file, denied write_file, run_command error, and unknown tool errors still veto.
    for (tool_info, expected) in [
        (
            json!({
                "name": "read_file",
                "error": {"type": "TOOL_ERROR", "message": "permission check failed for read_file \"/etc/hosts\": Permission denied"}
            }),
            "agy reported a tool error: read_file",
        ),
        (
            json!({
                "name": "write_file",
                "error": {"type": "TOOL_ERROR", "message": "permission check failed for write_file \"/tmp/out.txt\": Permission denied for write_file(/tmp/out.txt). Matches user-configured deny rule."}
            }),
            "agy reported a tool error: write_file",
        ),
        (
            json!({
                "name": "run_command",
                "error": {"type": "TOOL_ERROR", "message": "file does not exist"}
            }),
            "agy reported a tool error: run_command",
        ),
        (
            json!({
                "error": {"type": "TOOL_ERROR", "message": "file does not exist"}
            }),
            "agy reported a tool error",
        ),
    ] {
        let step = json!({
            "event": "step_update",
            "step_update": {"tool_info": tool_info}
        });
        let agy = host(dir, &format!("printf '%s\\n' '{step}' '{GOOD}'"));
        let reply = agy.run(&request(dir)).await;
        assert!(
            matches!(&reply, Err(AgentError::NoAnswer { stderr, stdout, .. })
                if stderr == expected && stdout.is_empty()),
            "{step}: {reply:?}"
        );
    }
}

#[tokio::test]
async fn agy_omits_add_dir_when_needs_skills_is_false_and_includes_it_when_true() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let agy = host(dir, &format!("printf '%s\\n' \"$@\" > argv\necho '{GOOD}'"));
    let read_args = || std::fs::read_to_string(dir.join("argv")).unwrap();

    // `needs_skills = false` -> omit `--add-dir` regardless of prompt text.
    let mut inlined = request(dir);
    inlined.needs_skills = false;
    inlined.prompt = "=== INLINED RUBRIC: review-rules ===\nrules\n=== END INLINED RUBRIC: review-rules ===\n\nASSIGNED LENS: **correctness**".into();
    agy.run(&inlined).await.unwrap();
    let flags = read_args();
    assert!(
        !flags.lines().any(|a| a == "--add-dir"),
        "expected no --add-dir when needs_skills is false: {flags}"
    );

    // `needs_skills = true` (e.g. specialty lens, catalogue path, consumer extra lens, or
    // non-inlined task) -> keep `--add-dir` even when prompt contains inlined fences.
    let mut needed = inlined.clone();
    needed.needs_skills = true;
    agy.run(&needed).await.unwrap();
    let flags = read_args();
    let flag = |name| flags.lines().skip_while(|l| *l != name).nth(1).unwrap();
    assert_eq!(Path::new(flag("--add-dir")), agy.skills);

    // Default `request()` sets `needs_skills = true` -> keeps `--add-dir`.
    let default_req = request(dir);
    assert!(default_req.needs_skills);
    agy.run(&default_req).await.unwrap();
    let flags = read_args();
    let flag = |name| flags.lines().skip_while(|l| *l != name).nth(1).unwrap();
    assert_eq!(Path::new(flag("--add-dir")), agy.skills);
}

#[expect(
    clippy::unwrap_used,
    reason = "missing or invalid settings fail the test"
)]
fn read_settings(dir: &Path) -> (String, Value) {
    let flags = std::fs::read_to_string(dir.join("argv")).unwrap();
    let raw = flags
        .lines()
        .skip_while(|a| *a != "--settings")
        .nth(1)
        .unwrap();
    let settings: Value = serde_json::from_str(raw).unwrap();
    (flags, settings)
}

fn strip_windows_verbatim_for_test(path: &Path) -> std::path::PathBuf {
    let Some(text) = path.to_str() else {
        return path.to_path_buf();
    };
    let Some(rest) = text.strip_prefix(r"\\?\") else {
        return path.to_path_buf();
    };
    if let Some(unc) = rest
        .strip_prefix(r"UNC\")
        .or_else(|| rest.strip_prefix(r"unc\"))
    {
        return std::path::PathBuf::from(format!(r"\\{unc}"));
    }
    std::path::PathBuf::from(rest)
}

fn expected_canonical_ancestor(path: &Path) -> Option<std::path::PathBuf> {
    let parent = path.parent()?;
    let file_name = path.file_name()?;
    let canon_parent = std::fs::canonicalize(parent).ok()?;
    Some(strip_windows_verbatim_for_test(&canon_parent).join(file_name))
}

#[tokio::test]
async fn agy_allows_validated_extra_read_files_without_exposing_run_dir_or_weakening_deny() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let run_dir = dir.join("run");
    let sub_dir = run_dir.join("sub");
    std::fs::create_dir_all(&sub_dir).unwrap();
    let consumers = run_dir.join("consumers.json");
    std::fs::write(&consumers, "{}").unwrap();
    let second = run_dir.join("other.json");
    std::fs::write(&second, "{}").unwrap();
    let missing = run_dir.join("missing.json");

    // Create real on-disk files behind traversal paths and unsafe-char dirs (on Unix) so
    // rejection proves `read_rule` stopped them rather than a missing-file check.
    let dot_traversal = run_dir.join(".").join("consumers.json");
    let parent_traversal = sub_dir.join("..").join("consumers.json");
    let mut rejected = vec![
        std::path::PathBuf::from("relative/consumers.json"),
        missing,
        dot_traversal,
        parent_traversal,
        std::path::PathBuf::from("/tmp/bad)path/consumers.json"),
        std::path::PathBuf::from("/tmp/bad(path/consumers.json"),
        std::path::PathBuf::from("/tmp/bad*path/consumers.json"),
        std::path::PathBuf::from("/tmp/bad?path/consumers.json"),
        std::path::PathBuf::from("/tmp/bad[path/consumers.json"),
        std::path::PathBuf::from("/tmp/bad]path/consumers.json"),
        std::path::PathBuf::from("/tmp/bad{path/consumers.json"),
        std::path::PathBuf::from("/tmp/bad}path/consumers.json"),
        std::path::PathBuf::from("/tmp/bad\npath/consumers.json"),
        std::path::PathBuf::from("/tmp/bad\rpath/consumers.json"),
        std::path::PathBuf::from("/tmp/bad\0path/consumers.json"),
    ];
    #[cfg(not(windows))]
    {
        for unsafe_dir in [
            "bad?dir", "bad[dir", "bad]dir", "bad{dir", "bad}dir", r"bad\dir",
        ] {
            let p = dir.join(unsafe_dir);
            std::fs::create_dir_all(&p).unwrap();
            let f = p.join("consumers.json");
            std::fs::write(&f, "{}").unwrap();
            rejected.push(f);
        }
    }

    let agy = host(dir, &format!("printf '%s\\n' \"$@\" > argv\necho '{GOOD}'"));
    let mut req = request(dir);
    req.needs_skills = false;
    req.extra_read_files.push(consumers.clone());
    req.extra_read_files.extend(rejected);
    req.extra_read_files.push(consumers.clone());
    req.extra_read_files.push(second.clone());
    agy.run(&req).await.unwrap();
    let (flags, settings) = read_settings(dir);
    assert!(
        !flags.lines().any(|a| a == "--add-dir"),
        "extra_read_files must never add --add-dir for the run dir: {flags}"
    );
    let mut expected_allow = vec!["command(*)".to_owned()];
    for p in [&consumers, &second] {
        let rule = format!("read_file({})", p.display());
        if !expected_allow.contains(&rule) {
            expected_allow.push(rule);
        }
        if let Some(canon) = expected_canonical_ancestor(p) {
            let canon_rule = format!("read_file({})", canon.display());
            if !expected_allow.contains(&canon_rule) {
                expected_allow.push(canon_rule);
            }
        }
    }
    assert_eq!(
        settings,
        json!({
            "agentMode": "",
            "toolPermission": "request-review",
            "allowNonWorkspaceAccess": false,
            "permissions": {
                "allow": expected_allow,
                "deny": [
                    "download_url(*)", "execute_url(*)", "mcp(*)", "read_url(*)",
                    "unsandboxed(*)", "write_file(*)"
                ]
            }
        })
    );
}

#[tokio::test]
async fn agy_rejects_directories_and_leaf_symlinks_directly_in_extra_read_files() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let run_dir = dir.join("run");
    std::fs::create_dir_all(&run_dir).unwrap();
    let target = dir.join("outside-secret.json");
    std::fs::write(&target, "{}").unwrap();

    let mut inputs = vec![run_dir.clone()];
    #[cfg(unix)]
    {
        let leaf_link = run_dir.join("consumers.json");
        std::os::unix::fs::symlink(&target, &leaf_link).unwrap();
        inputs.push(leaf_link);

        let dir_alias = dir.join("run-alias");
        std::os::unix::fs::symlink(&run_dir, &dir_alias).unwrap();
        inputs.push(dir_alias.join("consumers.json"));
    }

    let agy = host(dir, &format!("printf '%s\\n' \"$@\" > argv\necho '{GOOD}'"));
    let mut req = request(dir);
    req.needs_skills = false;
    req.extra_read_files = inputs;
    agy.run(&req).await.unwrap();
    let (flags, _settings) = read_settings(dir);
    check_permissions(&flags);
}

#[tokio::test]
async fn agy_extra_read_files_canonicalize_ancestors_and_skip_empty_or_probes() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let run_dir = dir.join("run");
    std::fs::create_dir_all(&run_dir).unwrap();
    let consumers = run_dir.join("consumers.json");
    std::fs::write(&consumers, "{}").unwrap();
    let agy = host(dir, &format!("printf '%s\\n' \"$@\" > argv\necho '{GOOD}'"));

    #[cfg(unix)]
    {
        let alias = dir.join("run-alias");
        std::os::unix::fs::symlink(&run_dir, &alias).unwrap();
        let aliased = alias.join("consumers.json");
        let canonical = expected_canonical_ancestor(&aliased).unwrap();
        assert_ne!(aliased, canonical);
        let mut sym_req = request(dir);
        sym_req.needs_skills = false;
        sym_req.extra_read_files = vec![aliased.clone()];
        agy.run(&sym_req).await.unwrap();
        let (_flags, settings) = read_settings(dir);
        assert_eq!(
            settings["permissions"]["allow"],
            json!([
                "command(*)",
                format!("read_file({})", aliased.display()),
                format!("read_file({})", canonical.display()),
            ])
        );

        // Symlinked ancestor whose canonical path contains an unsafe char emits only the safe
        // alias rule and suppresses the canonicalized ancestor rule.
        let unsafe_real = dir.join("real[bad]");
        std::fs::create_dir_all(&unsafe_real).unwrap();
        std::fs::write(unsafe_real.join("consumers.json"), "{}").unwrap();
        let clean_alias = dir.join("clean-alias");
        std::os::unix::fs::symlink(&unsafe_real, &clean_alias).unwrap();
        let aliased_unsafe = clean_alias.join("consumers.json");
        let mut unsafe_req = request(dir);
        unsafe_req.needs_skills = false;
        unsafe_req.extra_read_files = vec![aliased_unsafe.clone()];
        agy.run(&unsafe_req).await.unwrap();
        let (_flags, settings) = read_settings(dir);
        let allow = settings["permissions"]["allow"].as_array().unwrap();
        assert_eq!(
            allow,
            &vec![
                json!("command(*)"),
                json!(format!("read_file({})", aliased_unsafe.display())),
            ]
        );
        assert!(
            !allow
                .iter()
                .filter_map(Value::as_str)
                .any(|rule| rule.contains("real[bad]")),
            "canonical ancestor with unsafe chars must not be emitted: {allow:?}"
        );
    }

    // Empty `extra_read_files` emits only `command(*)`.
    agy.run(&request(dir)).await.unwrap();
    check_permissions(&read_settings(dir).0);

    // Schema-free preflight probes never receive extra `read_file` rules.
    let ok = json!({"event":"result","result":{"status":"SUCCESS","response":"OK","error":""}});
    let probe_agy = host(dir, &format!("printf '%s\\n' \"$@\" > argv\necho '{ok}'"));
    let mut probe_req = request(dir);
    probe_req.schema = None;
    probe_req.extra_read_files = vec![consumers];
    probe_agy.run(&probe_req).await.unwrap();
    check_permissions(&read_settings(dir).0);
}

fn add_dirs(flags: &str) -> Vec<std::path::PathBuf> {
    let mut dirs = Vec::new();
    let mut lines = flags.lines();
    while let Some(arg) = lines.next() {
        if arg == "--add-dir"
            && let Some(val) = lines.next()
        {
            dirs.push(std::path::PathBuf::from(val));
        }
    }
    dirs
}

#[tokio::test]
async fn agy_passes_add_dir_for_valid_extra_read_dirs_deduplicated_in_order() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let dir1 = dir.join("source-one");
    let dir2 = dir.join("source-two");
    std::fs::create_dir_all(&dir1).unwrap();
    std::fs::create_dir_all(&dir2).unwrap();
    let agy = host(dir, &format!("printf '%s\\n' \"$@\" > argv\necho '{GOOD}'"));
    std::fs::create_dir_all(&agy.skills).unwrap();

    // Empty `extra_read_dirs` with `needs_skills: true` -> only `[skills]`.
    let mut req = request(dir);
    agy.run(&req).await.unwrap();
    let flags = std::fs::read_to_string(dir.join("argv")).unwrap();
    assert_eq!(add_dirs(&flags), vec![agy.skills.clone()]);
    check_permissions(&flags);

    // Trailing `/` normalized, duplicates and `skills` deduplicated, order preserved.
    let dir1_slash = std::path::PathBuf::from(format!("{}/", dir1.display()));
    let skills_slash = std::path::PathBuf::from(format!("{}/", agy.skills.display()));
    req.extra_read_dirs = vec![
        skills_slash,
        dir1_slash,
        dir1.clone(),
        dir2.clone(),
        dir2.clone(),
    ];
    req.needs_skills = true;
    agy.run(&req).await.unwrap();
    let flags = std::fs::read_to_string(dir.join("argv")).unwrap();
    assert_eq!(
        add_dirs(&flags),
        vec![agy.skills.clone(), dir1.clone(), dir2.clone()]
    );
    check_permissions(&flags);

    // `needs_skills == false` -> only valid `extra_read_dirs` (`[dir1, dir2]`).
    req.needs_skills = false;
    req.extra_read_dirs = vec![dir1.clone(), dir2.clone()];
    agy.run(&req).await.unwrap();
    let flags = std::fs::read_to_string(dir.join("argv")).unwrap();
    assert_eq!(add_dirs(&flags), vec![dir1.clone(), dir2.clone()]);
    check_permissions(&flags);

    // When `needs_skills == false`, an explicit `extra_read_dirs` matching `skills` still passes once.
    req.extra_read_dirs = vec![agy.skills.clone(), agy.skills.clone()];
    agy.run(&req).await.unwrap();
    let flags = std::fs::read_to_string(dir.join("argv")).unwrap();
    assert_eq!(add_dirs(&flags), vec![agy.skills.clone()]);
}

#[tokio::test]
async fn agy_omits_extra_read_dirs_for_invalid_root_symlink_file_relative_traversal_or_probes() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let real_source = dir.join("source");
    let sub_dir = dir.join("sub");
    std::fs::create_dir_all(&real_source).unwrap();
    std::fs::create_dir_all(&sub_dir).unwrap();
    let regular_file = dir.join("source.txt");
    std::fs::write(&regular_file, "not a dir").unwrap();

    // Use an existing relative directory without `.`/`..` segments so `!is_absolute()` is exercised.
    let existing_rel = std::path::PathBuf::from("src");
    assert!(
        existing_rel.is_dir() && !existing_rel.is_absolute(),
        "test requires an existing relative directory"
    );

    let mut rejected = vec![
        dir.join("missing"),
        regular_file,
        existing_rel,
        std::path::PathBuf::from("."),
        dir.join(".").join("source"),
        sub_dir.join("..").join("source"),
        real_source.join("."),
        real_source.join(".."),
    ];
    #[cfg(not(windows))]
    rejected.push(std::path::PathBuf::from("/"));
    #[cfg(windows)]
    {
        rejected.push(std::path::PathBuf::from(r"C:\"));
        rejected.push(std::path::PathBuf::from(r"\\server\share\"));
    }
    #[cfg(unix)]
    {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;

        let link = dir.join("source-link");
        std::os::unix::fs::symlink(&real_source, &link).unwrap();
        let with_slash = std::path::PathBuf::from(format!("{}/", link.display()));
        rejected.push(link);
        rejected.push(with_slash);

        let non_utf8 = dir.join(OsStr::from_bytes(b"bad-\xff-source"));
        if cfg!(target_os = "linux") {
            std::fs::create_dir(&non_utf8).unwrap();
            assert!(std::fs::symlink_metadata(&non_utf8).is_ok_and(|m| m.is_dir()));
        } else {
            drop(std::fs::create_dir(&non_utf8));
        }
        rejected.push(non_utf8);
    }

    let agy = host(dir, &format!("printf '%s\\n' \"$@\" > argv\necho '{GOOD}'"));
    let mut req = request(dir);
    req.needs_skills = false;
    req.extra_read_dirs = rejected;
    agy.run(&req).await.unwrap();
    let flags = std::fs::read_to_string(dir.join("argv")).unwrap();
    assert_eq!(add_dirs(&flags), Vec::<std::path::PathBuf>::new());
    check_permissions(&flags);

    // Schema-free preflight probes never get `--add-dir`, even with valid `extra_read_dirs`.
    let ok = json!({"event":"result","result":{"status":"SUCCESS","response":"OK","error":""}});
    let probe_agy = host(dir, &format!("printf '%s\\n' \"$@\" > argv\necho '{ok}'"));
    let mut probe_req = request(dir);
    probe_req.schema = None;
    probe_req.needs_skills = true;
    probe_req.extra_read_dirs = vec![real_source];
    probe_agy.run(&probe_req).await.unwrap();
    let flags = std::fs::read_to_string(dir.join("argv")).unwrap();
    assert_eq!(add_dirs(&flags), Vec::<std::path::PathBuf>::new());
    check_permissions(&flags);
}

fn ambient_home_for_test() -> Option<std::path::PathBuf> {
    if let Some(h) = std::env::var_os("HOME").filter(|h| !h.is_empty()) {
        return Some(std::path::PathBuf::from(h));
    }
    #[cfg(windows)]
    if let Some(h) = std::env::var_os("USERPROFILE").filter(|h| !h.is_empty()) {
        return Some(std::path::PathBuf::from(h));
    }
    #[cfg(unix)]
    if let Ok(Some(user)) = nix::unistd::User::from_uid(nix::unistd::getuid())
        && !user.dir.as_os_str().is_empty()
    {
        return Some(user.dir);
    }
    None
}

#[tokio::test]
async fn agy_omits_sensitive_extra_read_dirs_and_allows_craft_sources_repo() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let dot_craft = dir.join(".craft");
    let dot_craft_runs = dot_craft.join("runs");
    let dot_craft_run_one = dot_craft_runs.join("r1");
    let dot_craft_projects = dot_craft.join("projects");
    let dot_craft_sources = dot_craft.join("sources");
    let dot_craft_sources_host = dot_craft_sources.join("github.com");
    let dot_craft_sources_org = dot_craft_sources_host.join("org");
    let dot_craft_sources_repo = dot_craft_sources_org.join("repo.0123456789ab@v1");
    let dot_craft_sources_solo_repo = dot_craft_sources_host.join("repo.0123456789ab@v1");
    std::fs::create_dir_all(&dot_craft_run_one).unwrap();
    std::fs::create_dir_all(&dot_craft_projects).unwrap();
    std::fs::create_dir_all(&dot_craft_sources_repo).unwrap();
    std::fs::create_dir_all(&dot_craft_sources_solo_repo).unwrap();

    let mut rejected = vec![
        dot_craft,
        dot_craft_runs,
        dot_craft_run_one,
        dot_craft_projects,
        dot_craft_sources,
        dot_craft_sources_host,
        dot_craft_sources_org,
    ];
    if let Some(home) = ambient_home_for_test().filter(|h| h.is_absolute() && h.is_dir()) {
        if let Some(parent) = home.parent().filter(|p| p.parent().is_some()) {
            rejected.push(parent.to_path_buf());
        }
        rejected.push(home);
    }

    let agy = host(dir, &format!("printf '%s\\n' \"$@\" > argv\necho '{GOOD}'"));
    let mut req = request(dir);
    req.needs_skills = false;
    req.extra_read_dirs = rejected;
    agy.run(&req).await.unwrap();
    let flags = std::fs::read_to_string(dir.join("argv")).unwrap();
    assert_eq!(add_dirs(&flags), Vec::<std::path::PathBuf>::new());
    check_permissions(&flags);

    req.extra_read_dirs = vec![
        dot_craft_sources_repo.clone(),
        dot_craft_sources_solo_repo.clone(),
    ];
    agy.run(&req).await.unwrap();
    let flags = std::fs::read_to_string(dir.join("argv")).unwrap();
    assert_eq!(
        add_dirs(&flags),
        vec![dot_craft_sources_repo, dot_craft_sources_solo_repo]
    );
    check_permissions(&flags);
}

#[tokio::test]
async fn agy_reads_craft_sources_dir_env_var() {
    if let Some(mode) = std::env::var_os("CRAFT_TEST_SOURCES_DIR_CHILD") {
        let base =
            std::path::PathBuf::from(std::env::var_os("CRAFT_TEST_SOURCES_DIR_BASE").unwrap());
        let srv = base.join("srv");
        let custom_sources = srv.join("custom-sources");
        let host_dir = custom_sources.join("github.com");
        let org_dir = host_dir.join("org");
        let repo_dir = org_dir.join("repo.0123456789ab@v1");

        let mut candidates = vec![
            srv,
            custom_sources.clone(),
            host_dir.clone(),
            org_dir,
            repo_dir.clone(),
        ];
        #[cfg(unix)]
        candidates.push(host_dir.join("public-org").join("secret.0123456789ab@v1"));

        let run_dir = base.join(if mode == "fail-closed" {
            "run-fail-closed"
        } else {
            "run-valid"
        });
        std::fs::create_dir_all(&run_dir).unwrap();
        let agy = host(
            &run_dir,
            &format!("printf '%s\\n' \"$@\" > argv\necho '{GOOD}'"),
        );
        let mut req = request(&run_dir);
        req.needs_skills = false;
        req.extra_read_dirs = candidates;
        agy.run(&req).await.unwrap();
        let flags = std::fs::read_to_string(run_dir.join("argv")).unwrap();
        if mode == "fail-closed" {
            assert_eq!(add_dirs(&flags), Vec::<std::path::PathBuf>::new());
        } else {
            assert_eq!(add_dirs(&flags), vec![repo_dir]);
        }
        check_permissions(&flags);
        return;
    }

    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path();
    let custom_sources = base.join("srv").join("custom-sources");
    let repo_dir = custom_sources.join("github.com/org/repo.0123456789ab@v1");
    std::fs::create_dir_all(&repo_dir).unwrap();
    #[cfg(unix)]
    {
        let private_org = custom_sources.join("github.com/private-org");
        let private_secret = private_org.join("secret.0123456789ab@v1");
        std::fs::create_dir_all(&private_secret).unwrap();
        std::os::unix::fs::symlink(&private_org, custom_sources.join("github.com/public-org"))
            .unwrap();
    }

    let exe = std::env::current_exe().unwrap();
    for (mode, sources_env) in [
        ("valid", custom_sources.as_os_str()),
        ("fail-closed", std::ffi::OsStr::new("relative/sources")),
    ] {
        let output = std::process::Command::new(&exe)
            .args(["--exact", "agy_reads_craft_sources_dir_env_var"])
            .env("CRAFT_TEST_SOURCES_DIR_CHILD", mode)
            .env("CRAFT_TEST_SOURCES_DIR_BASE", base)
            .env("CRAFT_SOURCES_DIR", sources_env)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "child mode={mode} failed:\nstdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }
}
