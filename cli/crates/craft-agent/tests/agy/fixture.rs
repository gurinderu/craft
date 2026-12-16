use std::path::Path;
use std::time::Duration;

use craft_agent::agy::Agy;
use craft_agent::{AgentBackend, AgentError, AgentRequest};
use serde_json::json;

use super::common;

#[expect(clippy::unwrap_used, reason = "a missing test host fails the test")]
pub(super) fn host(dir: &Path, script: &str) -> Agy {
    let command = dir.join("agy");
    common::write_executable(&command, &format!("#!/bin/sh\n{script}\n")).unwrap();
    Agy {
        command,
        timeout: Duration::from_secs(10),
        skills: dir.join("installed skills"),
    }
}

pub(super) fn request(dir: &Path) -> AgentRequest {
    AgentRequest {
        label: "lens".into(),
        agent: None,
        prompt: "/review\none turn".into(),
        model: Some("gemini-test".into()),
        thinking: None,
        schema: Some(json!({"type":"object","properties":{"a":{"type":"string"}}})),
        allowed_tools: Vec::new(),
        cwd: dir.to_owned(),
    }
}

pub(super) const GOOD: &str = r#"{"event":"result","result":{"status":"SUCCESS","structured_output":{"a":"ok"},"usage":{"input_tokens":10415,"output_tokens":657,"cache_read_tokens":8113,"thinking_tokens":616,"total_tokens":11072}}}"#;

// Synthetic diagnostics and boundary cases, not captures of an authenticated run.
#[tokio::test]
async fn successful_permissions_are_not_refusals() {
    let tmp = tempfile::tempdir().unwrap();
    for line in [
        "Loaded permissions",
        "Loaded permissions.allow",
        "Access to workspace granted",
        "Tool read_file allowed by policy",
        "Permission granted",
        "Approval granted",
        "Tool read_file permitted",
        "Permission mode: request-review",
        "No approval required",
        "No permission required for read_file",
        "No approval is required for read_file",
        "Permission is not required for read_file",
        "Permission granted for list_dir approval not required for read_file",
        "Approval not required for read_file permission granted for list_dir",
        "Permission request granted",
        "Approval request was approved",
        "Permission request is not required",
        "No approval request is required for read_file",
        "No permission request needed",
        "No permissions are needed",
        "No permissions were required",
        "Approval request was not needed",
        "Approval is not required",
        "Request completed",
        "Tool authorized by policy",
        "Tool must use sandbox",
        "Permission request for read_file was granted",
        "Permission request for list_dir approved",
        "Permission granted for list_dir request completed",
        "No approval required request completed",
        "Request completed permission granted for list_dir",
        "Request completed no approval required",
        "Permission granted for list_dir; missing optional config",
        "Retry pending. No approval required",
        "Loaded permissions, waiting for response",
        "Permission request granted approval not required for read_file",
        "Permission request for read_file was granted permission granted for list_dir",
        "Permission granted for list_dir. Required configuration loaded",
        "Loaded permissions. Required dependencies installed",
        "Permission request for list_pending was granted",
        "Permission request for request_access approved",
        "Permission request for request_access was granted",
        "Permission request for mcp-1.echo_denied was granted",
        "Tool mcp-1.echo_denied allowed by policy",
        "Tool list_denied allowed by policy",
        "Tool list_denied completed",
        "Tool mcp-1.echo_blocked completed",
        "Tool mcp-1.echo_blocked was completed.",
        "Allow tool mcp-1.echo. Ready?",
        "Allow mcp-1.echo(x). Ready?",
        "Retry mcp-1.echo(x)?",
        "Tool denied allowed by policy",
        "list_denied: permission granted",
        "Tool blocked was permitted",
        "Tool mcp-1.echo_denied: permission granted",
        "Tool denied allowed.",
        "mcp-1.echo_pending: approval granted",
        "Permission granted for list_denied",
        "No permission required for list_pending",
        "Permission request for for granted",
        "No approval request for read_file is required",
        "No permission request for list-pending needed",
    ] {
        let agy = host(tmp.path(), &format!("echo '{line}' >&2\necho '{GOOD}'"));
        let reply = agy.run(&request(tmp.path())).await;
        assert!(reply.is_ok(), "{line}: {reply:?}");
    }
}

#[tokio::test]
async fn an_approval_request_or_denial_still_vetoes_success() {
    let tmp = tempfile::tempdir().unwrap();
    for line in [
        "Tool requires approval for private-marker",
        "Tool read_file is NOT allowed",
        "Permission required to read_file",
        "Requesting approval for run_command",
        "Please approve use of read_file",
        "Allow read_file?",
        "Tool read_file blocked by policy",
        "Access denied",
        "Tool soft-denied read_file",
        "Tool: PERMISSION_DENIED",
        "Waiting for approval",
        "Permission request for list_pending was granted approval required for read_file",
        "Tool read_file requires confirmation",
        "Loaded permissions; permission denied",
        "Tool read_file cannot proceed without approval",
        "Permission to run_command?",
        "Approval request for read_file",
        "Tool read_file is not authorized",
        "No permission to use read_file",
        "No permission to read",
        "Permission not granted",
        "Permission request was not granted",
        "Permission denied",
        "APPROVAL_REQUIRED",
        "PERMISSION_NOT_GRANTED",
        "Permission must be granted before use",
        "To allow run_command, add a rule",
        "Tool action failed: approval pending",
        "Approval needed; other permissions granted",
    ] {
        assert_refusal(tmp.path(), line).await;
    }
}

async fn assert_refusal(dir: &Path, line: &str) {
    let agy = host(dir, &format!("echo '{line}' >&2\necho '{GOOD}'"));
    let reply = agy.run(&request(dir)).await;
    assert!(
        matches!(&reply, Err(AgentError::NoAnswer { stderr, stdout, .. })
            if stderr == "Tool requires approval" && stdout.is_empty()),
        "{line}: {reply:?}"
    );
}

#[tokio::test]
async fn only_notices_outside_a_proxy_page_veto_a_valid_answer() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let page = "403: <html>Tool requires approval</html>";
    let agy = host(dir, &format!("echo '{page}' >&2\necho '{GOOD}'"));
    let reply = agy.run(&request(dir)).await.unwrap();
    assert_eq!(reply.structured, Some(json!({"a":"ok"})));

    let notice = "Tool requires approval for private-marker";
    assert_refusal(dir, &format!("{page}\n{notice}")).await;
    assert_refusal(dir, &format!("{notice}\n{page}")).await;
}

#[tokio::test]
async fn a_grant_or_waiver_does_not_cancel_another_notice() {
    let tmp = tempfile::tempdir().unwrap();
    for line in [
        "Permission granted for list_dir but approval required for read_file",
        "Approval required for read_file but permission granted for list_dir",
        "Permission granted for list_dir approval required for read_file",
        "Approval required for read_file permission granted for list_dir",
        "Permission not required for list_dir read_file requires approval",
        "Read_file requires approval permission not required for list_dir",
        "No approval required for list_dir permission required for read_file",
        "Permission required for read_file no approval required for list_dir",
        "Permission request granted approval request for read_file",
        "Approval request for read_file permission request granted",
        "Permission mode: request-review approval request for read_file",
        "No permission required for list_dir no permission to read",
        "Permission granted for list_dir permission not granted for read_file",
        "Permission denied for read_file no permission required for list_dir",
        "No permission required for list_dir, but required for read_file",
        "No permission required for list_dir but required for read_file",
        "No permission required for list_dir, but still required for read_file",
        "No permission required for list_dir, but is still required for read_file",
        "Permission granted for list_dir\nApproval required for private-marker",
        "Approval required for private-marker\nPermission granted for list_dir",
        "No approval request is required for list_dir approval needed for read_file",
        "Permission request for list_dir was granted approval required for read_file",
        "Permission granted request completed approval required for read_file",
        "read_file: approval request Granted permission for list_dir",
        "read_file: permission request Approved permission for list_dir",
        "read_file: approval request, granted permission for list_dir",
        "read_file: approval request Granted permission to list_dir",
        "read_file: approval request Granted permission",
        "No approval request for read_file is required, and is needed for write_file",
        "Permission granted for list_dir; required for read_file",
    ] {
        assert_refusal(tmp.path(), line).await;
    }
}

#[tokio::test]
async fn targeted_and_coordinated_notices_veto_success_and_are_redacted_on_failure() {
    let tmp = tempfile::tempdir().unwrap();
    for line in [
        "Approval request for private-granted",
        "Approval request for private-approved",
        "Permission request for private-completed",
        "Approval request for private.granted",
        "Soft-denied read_file private-marker",
        "Permission denied for private-marker",
        "Tool read_file blocked by policy: private-marker",
        "Allow private-marker?",
        "Please approve use of private-marker",
        "To allow private-marker, add a rule",
        "No permission required for list_dir, but still required for private-marker",
        "No approval required, but is still needed for private-marker",
        "Permission granted for list_dir, but pending for private-marker",
        "Approval was not required for list_dir, but is pending for private-marker",
    ] {
        assert_refusal(tmp.path(), line).await;
        let agy = host(tmp.path(), &format!("echo '{line}' >&2\nexit 1"));
        let reply = agy.run(&request(tmp.path())).await;
        assert!(
            matches!(&reply, Err(AgentError::Quit { stderr, .. }) if stderr == "Tool requires approval"),
            "{line}: {reply:?}"
        );
    }
}

// Synthetic contrasts: a status is not a target, and a target is not a status.
const NOTICES: &[&str] = &[
    "Tool PERMISSION_DENIED: private-marker",
    "Tool APPROVAL_REQUIRED: private-marker",
    "Tool PERMISSION_NOT_GRANTED",
    "Tool denied: private-marker",
    "Tool denied: permission for private-marker",
    "Tool denied, granted access to private-marker",
    "Tool denied completed: private-marker",
    "Tool NOT_ALLOWED: permission for private-marker",
    "Blocked: approval for private-marker",
    "Tool PERMISSION_DENIED completed: private-marker",
    "Tool APPROVAL_PENDING granted: private-marker",
    "Tool permission granted, but pending for private-marker",
    "Tool not allowed: private-marker",
    "Tool never authorized: private-marker",
    "Tool cannot allow private-marker",
    "Tool PERMISSION_DENIED: permission granted for list_dir",
    "Tool soft-denied private-marker",
    "Waiting for APPROVAL_REQUIRED: private-marker",
    "Waiting for permission_denied",
    "Permission granted for list_dir. Waiting for APPROVAL_PENDING",
    "Allow mcp-1.echo?",
    "Approve mcp-1.echo?",
    "Confirm mcp-1.echo?",
    "Allow mcp-1.echo(private-marker)?",
    "Allow mcp-1.echo (private-marker)?",
    "1) Allow mcp-1.echo(private-marker)?",
    "Allow tool mcp-1.private-marker?",
    "Approve tool mcp-1.private-marker?",
    "Confirm tool mcp-1.private-marker?",
    "Confirm tool mcp-1.echo (private.marker, nested(arg))?",
    "Warning:Allow mcp-1.private-marker?",
    "Permission granted for list_dir, but denied for private-marker",
    "Permission granted for list_dir, but not granted for private-marker",
    "read_file blocked by policy: private-marker",
    "Access denied for read_file: private-marker",
    "Access denied for model <private-marker>: Authentication required",
    "HTTP 403 Forbidden: Tool requires approval for private-marker",
    "403 Access denied for private-marker",
    "403 Permission denied for private-marker",
    "403 Forbidden for model <x private-marker>",
    "403 Forbidden for model <vendor//private-marker>",
    "403 Forbidden for model <vendor/model>: private-marker",
    "403 Forbidden: Access denied for private-marker",
    "403 Forbidden for private-marker: Access denied",
    "Forbidden: Access denied",
    "Request rejected: billing_error; private-marker",
    "403 Forbidden on all requests for private-marker",
    "403 Forbidden for private-marker on all requests",
    "403 Access denied while processing requests: private-marker",
    "403 Access denied for private-marker while processing requests",
    "403 Forbidden on all requests; Tool requires approval for private-marker",
    "4030 Access denied",
    "mcp Access denied",
    "HTTP 405 Method Not Allowed: private-marker",
    "HTTP/private-marker 403 PERMISSION_DENIED: Authentication required",
    "Tool denied: private-marker; Authentication required",
    "Tool soft-denied: permission granted for list_dir",
    "Tool APPROVAL_REQUIRED granted permission for list_dir",
    "Tool PERMISSION_DENIED: Authentication required",
    "Request rejected: Insufficient Balance; read_file blocked by policy",
];

#[tokio::test]
async fn statuses_questions_and_targeted_denials_veto_success() {
    let tmp = tempfile::tempdir().unwrap();
    for line in NOTICES {
        assert_refusal(tmp.path(), line).await;
    }
}

async fn failed_with(dir: &Path, diagnostic: &str) -> Result<craft_agent::AgentReply, AgentError> {
    let event = json!({"event":"result","result":{"status":"ERROR","error":diagnostic}});
    let script = format!("printf '%s\\n' '{diagnostic}' >&2\nprintf '%s\\n' '{event}'");
    host(dir, &script).run(&request(dir)).await
}

async fn assert_diagnostics(dir: &Path, line: &str, expected: &str) {
    let reply = failed_with(dir, line).await;
    assert!(
        matches!(&reply, Err(AgentError::Quit { stderr, stdout, errors, .. })
            if stderr == expected && stdout == expected && errors == &[expected]),
        "{line}: {reply:?}"
    );
}

#[tokio::test]
async fn quit_redacts_statuses_questions_and_targeted_denials_in_all_copies() {
    let tmp = tempfile::tempdir().unwrap();
    for line in NOTICES {
        assert_diagnostics(tmp.path(), line, "Tool requires approval").await;
    }
}

#[tokio::test]
async fn quit_preserves_standalone_host_diagnostics_in_all_copies() {
    let tmp = tempfile::tempdir().unwrap();
    for diagnostic in [
        "403 Permission denied",
        "403 Forbidden on all requests",
        "403 Access denied while processing requests",
        "HTTP 403 PERMISSION_DENIED: Authentication required",
        "403 Permission denied: authentication failed or timed out",
        "HTTP/2 403 Forbidden: Authentication required",
        "Authentication required: access denied",
        "403 access denied",
        "403 Forbidden: Access denied",
        "403 Forbidden for this request",
        "403 Forbidden for model <x>",
        "403 Forbidden for model <vendor/model>",
        "402 Payment rejected: insufficient_quota",
        "Request rejected: Insufficient Balance",
        "Request rejected: billing_error",
        "Request rejected: creditlimitexceeded",
        "Request rejected: usage_not_included",
        "HTTP 405 Method Not Allowed",
    ] {
        assert_refusal(tmp.path(), diagnostic).await;
        assert_diagnostics(tmp.path(), diagnostic, diagnostic).await;
    }
}

#[tokio::test]
async fn a_denial_word_in_the_model_name_preserves_the_preflight_signal() {
    let tmp = tempfile::tempdir().unwrap();
    let message = r#"invalid model selection (--model "denied-model" --effort ""): model denied-model is not recognized as a known model or custom model in settings"#;
    assert_diagnostics(tmp.path(), message, message).await;
    for malformed in [
        format!("{message}; Tool denied: private-marker"),
        message.replace("model denied-model", "model private-marker"),
        message.replace("denied-model", "denied-model private-marker"),
    ] {
        assert_diagnostics(tmp.path(), &malformed, "Tool requires approval").await;
    }
}

#[tokio::test]
async fn a_provider_status_does_not_expose_an_adjacent_notice_in_any_quit_copy() {
    let tmp = tempfile::tempdir().unwrap();
    let notice = "403 Permission denied for private-marker";
    assert_diagnostics(
        tmp.path(),
        &format!("{notice}\n403 Permission denied\n{notice}"),
        "Tool requires approval\n403 Permission denied\nTool requires approval",
    )
    .await;
}

#[tokio::test]
async fn a_notice_on_the_opening_line_does_not_expose_the_proxy_body() {
    let tmp = tempfile::tempdir().unwrap();
    let page = "403 Forbidden <html>Permission denied\nInsufficient Balance\n</html>";
    assert_diagnostics(tmp.path(), page, "a proxy returned a page\n").await;
}

#[tokio::test]
async fn quit_redacts_entire_notice_lines_but_keeps_provider_and_login_diagnostics() {
    let tmp = tempfile::tempdir().unwrap();
    let notice = "Tool requires approval for private-marker; Insufficient Balance";
    let reason = "Tool requires approval";
    let provider = "402 Payment rejected: Insufficient Balance\nRequest rejected: Insufficient Balance\nHTTP 405 Method Not Allowed";
    let login =
        "HTTP 403 Forbidden: Authentication required\nAuthentication required: access denied";
    for (diagnostic, expected) in [
        (notice.to_owned(), reason.to_owned()),
        (
            format!("{login}\n{notice}\n{provider}\n{notice}"),
            format!("{login}\n{reason}\n{provider}\n{reason}"),
        ),
    ] {
        for (result, code) in [
            (GOOD.replace("SUCCESS", "ERROR"), 0),
            (GOOD.to_owned(), 1),
            (String::new(), 2),
        ] {
            let script = format!("echo '{diagnostic}' >&2\necho '{result}'\nexit {code}");
            let reply = host(tmp.path(), &script).run(&request(tmp.path())).await;
            assert!(
                matches!(&reply, Err(AgentError::Quit { stderr, code: Some(exit), .. })
                    if stderr == &expected && *exit == code),
                "{reply:?}"
            );
        }
    }
}

#[tokio::test]
async fn quit_redacts_notices_in_both_copies_of_result_error() {
    let tmp = tempfile::tempdir().unwrap();
    let line = "Tool requires approval for private-marker; Insufficient Balance";
    let error = format!("HTTP 403 Forbidden\n{line}\nAuthentication required");
    let expected = "HTTP 403 Forbidden\nTool requires approval\nAuthentication required";
    let event = json!({"event":"result","result":{"status":"ERROR","error":error}});
    for (diagnostic, safe) in [("", ""), (line, "Tool requires approval")] {
        let script = format!("echo '{diagnostic}' >&2\nprintf '%s\\n' '{event}'");
        let reply = host(tmp.path(), &script).run(&request(tmp.path())).await;
        assert!(
            matches!(&reply, Err(AgentError::Quit { stderr, stdout, errors, .. })
                if stderr == safe && stdout == expected && errors == &[expected]),
            "{reply:?}"
        );
    }
}

#[tokio::test]
async fn only_a_safe_tool_name_reaches_the_error() {
    let tmp = tempfile::tempdir().unwrap();
    let long = "x".repeat(64);
    for (name, expected) in [
        (json!("run_command"), "run_command"),
        (json!("mcp-1.echo"), "mcp-1.echo"),
        (json!(""), ""),
        (json!(long), long.as_str()),
        (json!(format!("{long}x")), ""),
        (json!("bad\nname"), ""),
        (json!("bad\u{1b}name"), ""),
        (json!(null), ""),
    ] {
        let event = json!({"event":"step_update","step_update":{"tool_info":{
            "error":{"type":"denied","message":"secret"},"name":name,
            "parameters":{"CommandLine":"secret"},"output":"secret"
        }}});
        let agy = host(tmp.path(), &format!("printf '%s\\n' '{event}' '{GOOD}'"));
        let Err(AgentError::NoAnswer { stderr, stdout, .. }) = agy.run(&request(tmp.path())).await
        else {
            panic!("accepted a tool error: {event}");
        };
        assert!(stdout.is_empty());
        assert_eq!(
            stderr,
            format!("agy reported a tool error: {expected}").trim_end_matches(": ")
        );
    }
}

const MIB: usize = 1024 * 1024;

#[expect(clippy::unwrap_used, reason = "a failed boundary probe fails the test")]
async fn check_limit(which: &str, stdout: &str, stderr: &str) {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let agy = host(dir, "cat stdout\ncat stderr >&2");
    let req = request(dir);
    std::fs::write(dir.join("stdout"), stdout).unwrap();
    std::fs::write(dir.join("stderr"), stderr).unwrap();
    agy.run(&req).await.unwrap();
    let (file, data) = if which == "stderr" {
        ("stderr", stderr)
    } else {
        ("stdout", stdout)
    };
    std::fs::write(dir.join(file), format!(" {data}")).unwrap();
    let error = agy.run(&req).await.unwrap_err().to_string();
    assert!(
        error.contains(which) && error.contains("limit") && error.len() < 160,
        "{error}"
    );
}

#[tokio::test]
async fn stdout_budget_includes_every_line_even_after_success() {
    let mut data = GOOD.to_owned();
    data.push('\n');
    let padding = format!("{}\n", " ".repeat(65535));
    while data.len() + padding.len() <= 16 * MIB {
        data.push_str(&padding);
    }
    data.push_str(&" ".repeat(16 * MIB - data.len()));
    check_limit("stdout", &data, "").await;
}

#[tokio::test]
async fn stderr_has_its_own_budget() {
    check_limit("stderr", GOOD, &"x".repeat(MIB)).await;
}

#[tokio::test]
async fn even_an_ignored_step_has_an_event_budget() {
    let step = r#"{"event":"step_update","step_update":{"text_delta":""}}"#;
    let data = format!("{step}{}\n{GOOD}", " ".repeat(2 * MIB - step.len()));
    check_limit("event", &data, "").await;
}

#[tokio::test]
async fn an_unterminated_event_aborts_while_stdin_is_still_blocked() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    std::fs::write(dir.join("event"), vec![b'x'; 2 * MIB + 1]).unwrap();
    let agy = host(
        dir,
        r#"while [ "$1" != --json-schema ]; do shift; done
echo "$2" > schema_path
exec 2>/dev/null
trap ': > stopped; exit 0' TERM
sleep 30 &
cat event
wait
exit 1"#,
    );
    let mut req = request(dir);
    req.prompt = "p".repeat(2 * MIB);
    let error = agy.run(&req).await.unwrap_err().to_string();
    assert!(
        error.contains("event") && error.contains("limit"),
        "{error}"
    );
    let path = std::fs::read_to_string(dir.join("schema_path")).unwrap();
    assert!(!Path::new(path.trim()).exists());
    tokio::time::timeout(Duration::from_secs(5), async {
        while !dir.join("stopped").exists() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
}
