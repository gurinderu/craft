use std::path::Path;
use std::time::Duration;

use craft_agent::agy::Agy;
use craft_agent::{AgentBackend, AgentError, AgentRequest, Spent, Usage};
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
        needs_skills: true,
        extra_read_files: Vec::new(),
        extra_read_dirs: Vec::new(),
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
        "403 requests processed",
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
        "Tool list_denied completed. Permission granted",
        "Tool mcp-1.echo_denied completed; approval granted",
        "Tool list_denied was completed! Permission granted",
        "Tool mcp-1.echo_blocked completed",
        "Tool mcp-1.echo_blocked was completed.",
        "Allow tool mcp-1.echo. Ready?",
        "Allow mcp-1.echo(x). Ready?",
        "Allow mcp-1.echo(\n  \"private-marker)\"\n). Ready?",
        "Allow mcp-1.echo(x)\nRetry?",
        "Allow mcp-1.echo(\"not)?\", nested(x)). Ready?",
        "Allow mcp-1.echo(\"text\nAllow mcp-1.echo(x)?\nend\"). Ready?",
        "Allow mcp-1.echo(x)\n402 Payment Required",
        "Retry mcp-1.echo(\n  \"private-marker(\"\n)?",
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
    let diagnostic = line.replace('\'', "'\\''");
    let mut req = request(dir);
    for result in [
        GOOD,
        r#"{"event":"result","result":{"status":"SUCCESS","response":"OK"}}"#,
    ] {
        let agy = host(
            dir,
            &format!("printf '%s\\n' '{diagnostic}' >&2\necho '{result}'"),
        );
        let reply = agy.run(&req).await;
        assert!(
            matches!(&reply, Err(AgentError::NoAnswer { stderr, stdout, .. })
                if stderr == "Tool requires approval" && stdout.is_empty()),
            "{line}: {reply:?}"
        );
        req.schema = None;
    }
}

#[tokio::test]
async fn only_notices_outside_a_proxy_page_veto_a_valid_answer() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let notice = "Tool requires approval for private-marker";
    for page in [
        "403: <html>Tool requires approval</html>".to_owned(),
        format!("<html>\n<body>\n{notice}\n</body>\n</html>"),
    ] {
        let agy = host(dir, &format!("printf '%s\\n' '{page}' >&2\necho '{GOOD}'"));
        let reply = agy.run(&request(dir)).await.unwrap();
        assert_eq!(reply.structured, Some(json!({"a":"ok"})));

        assert_refusal(dir, &format!("{page}\n{notice}")).await;
        assert_refusal(dir, &format!("{notice}\n{page}")).await;
    }
}

#[tokio::test]
async fn shared_page_boundaries_leave_only_real_notices_on_success() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let notice = "Tool requires approval for private-marker";
    let page = format!(
        "403 Forbidden\nServer: nginx\nDate: Wed, 16 Dec 2026 10:00:00 GMT\n\
         <!doctype html><body>\n{notice}\n</html> (HTTP 503)\n<!--\n{notice}\n-->"
    );
    let agy = host(dir, &format!("printf '%s\\n' '{page}' >&2\necho '{GOOD}'"));
    let reply = agy.run(&request(dir)).await.unwrap();
    assert_eq!(reply.structured, Some(json!({"a":"ok"})));
    assert_refusal(dir, &format!("{notice}\n{page}")).await;
    assert_refusal(dir, &format!("{page}\n{notice}")).await;
}

#[tokio::test]
async fn multiline_suffix_elements_hide_only_the_embedded_notice() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let notice = "Tool requires approval for private-marker";
    for root in ["<html>x</html>", "<gateway><gateway/></gateway>"] {
        let page =
            format!("{root}<section><script>\n</section>\n{notice}\n</script></section><br>");
        let agy = host(dir, &format!("printf '%s\\n' '{page}' >&2\necho '{GOOD}'"));
        let reply = agy.run(&request(dir)).await.unwrap();
        assert_eq!(reply.structured, Some(json!({"a":"ok"})));
        assert_refusal(dir, &format!("{page}\n{notice}")).await;
        assert_diagnostics(
            dir,
            &format!("{page}\n402 Payment Required"),
            "a proxy returned a page\n402 Payment Required",
        )
        .await;
    }
}

#[tokio::test]
async fn inline_command_markup_does_not_hide_an_approval_notice() {
    let tmp = tempfile::tempdir().unwrap();
    for diagnostic in [
        "Tool requires approval for echo '<div>'",
        "echo '<div>'\nTool requires approval for private-marker",
    ] {
        assert_refusal(tmp.path(), diagnostic).await;
    }
}

#[tokio::test]
async fn diagnostics_after_a_closed_page_and_comment_are_independent() {
    let tmp = tempfile::tempdir().unwrap();
    let page = "<html>gateway</html>\n<!-- gateway -->";
    let denied = format!("{page}\nTool requires approval for private-marker");
    assert_refusal(tmp.path(), &denied).await;
    let reply = failed_with(tmp.path(), &format!("{page}\n402 Payment Required")).await;
    let Err(AgentError::Quit {
        stderr,
        stdout,
        errors,
        ..
    }) = reply
    else {
        panic!("expected a provider refusal: {reply:?}");
    };
    let remaining = stderr.trim_start_matches("a proxy returned a page\n");
    assert_eq!(remaining, "402 Payment Required");
    assert_eq!(stdout, stderr);
    assert_eq!(errors, [stderr]);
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
    "Tool denied granted permission for private-marker",
    "Tool denied granted: permission for private-marker",
    "Tool list_denied completed. Permission required for private-marker",
    "Tool NOT_ALLOWED: permission for private-marker",
    "Blocked: approval for private-marker",
    "Tool PERMISSION_DENIED completed: private-marker",
    "Tool DENIED_BY_POLICY completed: private-marker",
    "Tool denied-by-policy completed: private-marker",
    "Tool PERMISSION.DENIED completed: private-marker",
    "Tool APPROVAL.PENDING completed: private-marker",
    "Tool NOT.ALLOWED completed: private-marker",
    "Tool NEVER.AUTHORIZED completed: private-marker",
    "Tool NEVER_ALLOWED completed: private-marker",
    "Tool CANNOT-ALLOW: permission for private-marker",
    "Tool DENIED_BY_POLICY: permission for private-marker",
    "Tool BLOCKED_BY_POLICY: permission for private-marker",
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
    r#"Allow mcp-1.echo("private-marker)")?"#,
    r#"Allow mcp-1.echo("private-marker(")?"#,
    r#"Allow mcp-1.echo("private-\"marker)")?"#,
    r"Allow mcp-1.echo('private-\'marker(')?",
    r#"Allow mcp-1.echo("private-marker\\")?"#,
    r"Allow mcp-1.echo(private-marker\))?",
    "Allow mcp-1.echo(outer(inner(private-marker)))?",
    "Allow mcp-1.echo(\n  private-marker\n)?",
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
    "Request rejected: Package has expired; private-marker",
    "Payment rejected: Plan does not yet include private-marker",
    "Request rejected: package_has_expired",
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

fn failing_host(dir: &Path, diagnostic: &str) -> Agy {
    let event = json!({"event":"result","result":{"status":"ERROR","error":diagnostic}});
    let event = event.to_string().replace('\'', "'\\''");
    let diagnostic = diagnostic.replace('\'', "'\\''");
    let script = format!("printf '%s\\n' '{diagnostic}' >&2\nprintf '%s\\n' '{event}'");
    host(dir, &script)
}

async fn failed_with(dir: &Path, diagnostic: &str) -> Result<craft_agent::AgentReply, AgentError> {
    failing_host(dir, diagnostic).run(&request(dir)).await
}

async fn assert_diagnostics(dir: &Path, line: &str, expected: &str) {
    let agy = failing_host(dir, line);
    let mut req = request(dir);
    for schema in [req.schema.take(), None] {
        req.schema = schema;
        let reply = agy.run(&req).await;
        assert!(
            matches!(&reply, Err(AgentError::Quit { stderr, stdout, errors, .. })
                if stderr == expected && stdout == expected && errors == &[expected]),
            "{line}: {reply:?}"
        );
    }
}

#[tokio::test]
async fn agy_quit_keeps_usage_once_without_a_price() {
    let tmp = tempfile::tempdir().unwrap();
    let error = GOOD.replace("SUCCESS", "ERROR");
    for (result, code) in [(error.as_str(), 0), (&error, 1), (GOOD, 1)] {
        let agy = host(tmp.path(), &format!("echo '{result}'\nexit {code}"));
        let reply = agy.run(&request(tmp.path())).await;
        assert!(
            matches!(reply, Err(AgentError::Quit { code: Some(exit), .. }) if exit == code),
            "{reply:?}"
        );
        let spent = Spent::of(&reply);
        assert_eq!(
            spent.usage,
            Some(Usage {
                input: 10415,
                output: 657,
                cache_read: 8113,
                cache_write: 0,
            })
        );
        assert_eq!(spent.cost_usd, None);
    }
}

#[tokio::test]
async fn agy_quit_copies_only_the_final_error_not_step_tool_or_response_text() {
    let tmp = tempfile::tempdir().unwrap();
    let step = json!({"event":"step_update","step_update":{
        "text_delta":"Authentication required",
        "tool_info":{"output":"Weekly limit reached","error":{"message":"Authentication required"}}
    }});
    let error = "peer disconnected";
    let result = json!({"event":"result","result":{
        "status":"ERROR","response":"Weekly limit reached","error":error
    }});
    let agy = host(
        tmp.path(),
        &format!("printf '%s\\n' '{step}' '{result}'\nexit 1"),
    );
    let mut req = request(tmp.path());
    for schema in [req.schema.take(), None] {
        req.schema = schema;
        let reply = agy.run(&req).await;
        assert!(
            matches!(&reply, Err(AgentError::Quit { stderr, stdout, errors, .. })
                if stderr.is_empty() && stdout == error && errors == &[error]),
            "{reply:?}"
        );
    }
}

#[tokio::test]
async fn cookies_never_reach_a_quit_copy_with_or_without_a_page() {
    let tmp = tempfile::tempdir().unwrap();
    let diagnostic = "HTTP 502 Bad Gateway\npeer disconnected\n";
    for (page, replacement) in [
        ("", ""),
        ("<html>private-marker</html>\n", "a proxy returned a page\n"),
    ] {
        let input = format!(
            "{diagnostic}{page}\u{feff} SeT-Cookie : session=private-marker\r402 Payment Required"
        );
        assert_diagnostics(
            tmp.path(),
            &input,
            &format!("{diagnostic}{replacement}402 Payment Required"),
        )
        .await;
    }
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
        "HTTP/2.0 403 Forbidden",
        "403 Forbidden: Not signed in",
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
        "Request rejected: Package has expired",
        "Request rejected: Plan does not yet include",
        "402 Payment rejected: Plan does not yet include.",
        "HTTP 405 Method Not Allowed",
    ] {
        assert_refusal(tmp.path(), diagnostic).await;
        assert_diagnostics(tmp.path(), diagnostic, diagnostic).await;
    }
}

#[tokio::test]
async fn explained_refusals_survive_only_on_failure_and_without_tool_details() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    for line in [
        "403 Access denied because requests to this model require additional tokens",
        "403 Permission denied since the account has insufficient tokens",
        "403 Forbidden as requests are disabled",
        "403 Forbidden after 3 attempts to send requests",
        "403 Access denied after 5 seconds while processing requests",
        "403 Access denied after 10 requests",
        "403 Forbidden beyond 7 API calls",
    ] {
        assert_refusal(dir, line).await;
        for (stderr, error) in [(line, None), ("", Some(line))] {
            let event = json!({"event":"result","result":{"status":"ERROR","error":error}});
            let script = format!("echo '{stderr}' >&2\necho '{event}'\nexit 1");
            let reply = host(dir, &script).run(&request(dir)).await;
            assert!(
                matches!(&reply, Err(AgentError::Quit {
                    code: Some(1), stderr: err, stdout, errors, ..
                }) if err == stderr && stdout == error.unwrap_or_default() && errors == error.as_slice()),
                "{line}: {reply:?}"
            );
        }
        for suffix in [
            " for tool private-marker",
            ": private-marker",
            " private-marker",
        ] {
            assert_diagnostics(dir, &format!("{line}{suffix}"), "Tool requires approval").await;
        }
    }
    for line in [
        "403 Forbidden after private-marker requests",
        "403 Forbidden after 3private-marker requests",
        "403 Forbidden after  requests",
        "403 Forbidden after 3 private-marker",
        "403 Forbidden private-marker 10 requests",
    ] {
        assert_diagnostics(dir, line, "Tool requires approval").await;
    }
}

#[tokio::test]
async fn a_model_namespace_is_not_markup_on_success() {
    let tmp = tempfile::tempdir().unwrap();
    assert_refusal(tmp.path(), "403 Forbidden for model <main/model>").await;
}

#[tokio::test]
async fn a_model_namespace_is_not_markup_on_failure() {
    let tmp = tempfile::tempdir().unwrap();
    let line = "403 Forbidden for model <main/model>";
    assert_diagnostics(
        tmp.path(),
        &format!("{line} <html>private-marker</html>"),
        "a proxy returned a page\n",
    )
    .await;
    assert_diagnostics(tmp.path(), line, line).await;
}

#[tokio::test]
async fn an_approval_question_ends_after_the_outer_call_and_question_mark() {
    let tmp = tempfile::tempdir().unwrap();
    for sep in ["\n", "\r", "\r\n"] {
        for question in [
            "Allow mcp-1.echo(\n  private-marker\n)?",
            "Confirm tool mcp-1.echo (nested(\n\"a\\\" )?\"\n),\n402 Payment Required\n)\n  ?",
            "Approve mcp-1.echo(\n'(?',\nprivate-marker\n  ) ?",
            "Approve tool\n  mcp-1.echo(\n\nprivate-marker\n)?",
            "Allow mcp-1.echo(x)? Confirm mcp-1.echo(\nprivate-marker\n)?",
        ] {
            let question = question.replace('\n', sep);
            assert_refusal(tmp.path(), &question).await;
            let mixed = format!("403 Forbidden{sep}{question}{sep}402 Payment Required");
            assert_diagnostics(
                tmp.path(),
                &mixed,
                "403 Forbidden\nTool requires approval\n402 Payment Required",
            )
            .await;
        }
    }
    assert_diagnostics(
        tmp.path(),
        "Allow mcp-1.echo(\nprivate-marker\n)?\n  402 Payment Required",
        "Tool requires approval\n  402 Payment Required",
    )
    .await;
}

#[tokio::test]
async fn a_truncated_call_does_not_hide_the_next_question_on_success() {
    let tmp = tempfile::tempdir().unwrap();
    assert_refusal(
        tmp.path(),
        "Allow mcp-1.echo(\nAllow mcp-1.echo(private-marker)?",
    )
    .await;
}

#[tokio::test]
async fn quit_redacts_complete_questions_after_truncated_calls() {
    let tmp = tempfile::tempdir().unwrap();
    let prefix = "Allow mcp-1.echo(";
    assert_diagnostics(
        tmp.path(),
        "Allow mcp-1.echo(\nAllow mcp-1.echo(private-marker)?",
        "Allow mcp-1.echo(\nTool requires approval",
    )
    .await;
    for (broken, sep, question) in [
        (
            prefix,
            "\n",
            "Allow mcp-1.echo('text\n)?\nprivate-marker')?",
        ),
        (
            "Allow mcp-1.echo(\"",
            "\r",
            "Confirm tool mcp-1.private-marker?",
        ),
        (
            prefix,
            "\r\n",
            "Approve mcp-1.echo(\n  \"x\\\" )?\",\n  nested(private-marker)\n) ?",
        ),
    ] {
        assert_diagnostics(
            tmp.path(),
            &format!("{broken}{sep}{question}{sep}402 Payment Required"),
            &format!("{broken}\nTool requires approval\n402 Payment Required"),
        )
        .await;
    }
    let many = format!("{prefix}\n").repeat(4096);
    assert_diagnostics(
        tmp.path(),
        &format!("{many}Allow mcp-1.echo(private-marker)?"),
        &format!("{many}Tool requires approval"),
    )
    .await;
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
async fn colon_qualified_model_names_survive_failure_without_exposing_tails() {
    let tmp = tempfile::tempdir().unwrap();
    let selection = r#"invalid model selection (--model "vendor:denied" --effort ""): model vendor:denied is not recognized as a known model or custom model in settings"#;
    for diagnostic in [
        "403 Forbidden for model <google:gemini-2.5-pro>",
        "403 Forbidden for model <vendor:billing_error>",
        "HTTP/2 403 Forbidden for model <google:gemini-2.5-pro>",
        "403: model <vendor:billing_error> is unavailable",
        "403: model <vendor:denied> is unavailable",
        selection,
    ] {
        assert_diagnostics(tmp.path(), diagnostic, diagnostic).await;
    }
    for notice in [
        "403 Forbidden for model <google:gemini-2.5-pro>: private-marker",
        "403 Forbidden for model <google:gemini-2.5-pro>: Tool requires approval for private-marker",
        "403 Forbidden for model <vendor::private-marker>",
        "403 Forbidden for model <vendor:private-marker:>",
        "403: model <vendor:denied> is unavailable: private-marker",
        "403: model <vendor::denied> is unavailable",
        "model <vendor:denied> is unavailable",
        &format!("{selection}; Tool denied: private-marker"),
        &selection.replace("vendor:denied", "vendor::denied"),
    ] {
        assert_diagnostics(tmp.path(), notice, "Tool requires approval").await;
    }
    assert_diagnostics(
        tmp.path(),
        "403 Forbidden for model <vendor:private-marker/>",
        "a proxy returned a page\n",
    )
    .await;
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
async fn a_bom_does_not_turn_a_provider_refusal_into_a_notice_or_hide_a_target() {
    let tmp = tempfile::tempdir().unwrap();
    let refusal = "\u{feff}403 Forbidden on all requests";
    assert_diagnostics(tmp.path(), refusal, refusal).await;
    let padded = "warning\n \u{feff}\t403 Forbidden on all requests";
    assert_diagnostics(tmp.path(), padded, padded).await;
    assert_diagnostics(
        tmp.path(),
        "\u{feff}403 Permission denied for private-marker",
        "Tool requires approval",
    )
    .await;
}

#[tokio::test]
async fn all_line_endings_separate_notices_from_independent_diagnostics() {
    let tmp = tempfile::tempdir().unwrap();
    let refusal = "403 Forbidden on all requests";
    let notice = "Tool requires approval for private-marker";
    for sep in ["\r", "\n", "\r\n"] {
        assert_diagnostics(
            tmp.path(),
            &format!("{refusal}{sep}{notice}"),
            &format!("{refusal}\nTool requires approval"),
        )
        .await;
        assert_diagnostics(
            tmp.path(),
            &format!("{notice}{sep}{refusal}"),
            &format!("Tool requires approval\n{refusal}"),
        )
        .await;
        let script = format!("echo 'Loaded permissions{sep}Retry pending' >&2\necho '{GOOD}'");
        let reply = host(tmp.path(), &script).run(&request(tmp.path())).await;
        assert!(reply.is_ok(), "{sep:?}: {reply:?}");
    }
}

#[tokio::test]
async fn wrapped_targets_and_arguments_stay_private_in_every_quit_copy() {
    let tmp = tempfile::tempdir().unwrap();
    let refusal = "403 Forbidden on all requests";
    for sep in ["\n", "\r", "\r\n"] {
        for notice in [
            "403 Permission denied for\n  private-marker",
            "Tool requires approval for\n  echo\n\tprivate-marker",
            "Tool requires approval for echo\n  Insufficient Balance private-marker",
        ] {
            let wrapped = notice.replace('\n', sep);
            assert_diagnostics(tmp.path(), &wrapped, "Tool requires approval").await;
            assert_diagnostics(
                tmp.path(),
                &format!("{refusal}{sep}{wrapped}{sep}402 Payment Required"),
                &format!("{refusal}\nTool requires approval\n402 Payment Required"),
            )
            .await;
        }
    }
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
            "error":{"type":"TOOL_ERROR","message":"secret"},"name":name,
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
