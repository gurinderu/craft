use std::process::{ExitStatus, Output};

use serde_json::{Value, json};

use super::*;

#[cfg(unix)]
fn ok_status() -> ExitStatus {
    use std::os::unix::process::ExitStatusExt;
    ExitStatus::from_raw(0)
}

#[cfg(windows)]
fn ok_status() -> ExitStatus {
    use std::os::windows::process::ExitStatusExt;
    ExitStatus::from_raw(0)
}

fn ok_output(events: &[Value], stderr: &str) -> Output {
    let mut stdout = String::new();
    for event in events {
        stdout.push_str(&event.to_string());
        stdout.push('\n');
    }
    Output {
        status: ok_status(),
        stdout: stdout.into_bytes(),
        stderr: stderr.as_bytes().to_vec(),
    }
}

fn success_result(denied_actions: &Value) -> Value {
    json!({
        "event": "result",
        "result": {
            "status": "SUCCESS",
            "structured_output": {"a": "ok"},
            "denied_actions": denied_actions,
            "error": "",
            "usage": {
                "input_tokens": 100,
                "output_tokens": 20,
                "cache_read_tokens": 10,
                "total_tokens": 120
            }
        }
    })
}

fn tool_step(tool_info: &Value) -> Value {
    json!({
        "event": "step_update",
        "step_update": {
            "state": "ERROR",
            "step_type": "tool",
            "tool_info": tool_info
        }
    })
}

fn assert_approval(out: &Output, label: &str) {
    let err = read(out, true).unwrap_err();
    assert!(
        matches!(&err, AgentError::NoAnswer { stderr, stdout, .. }
            if stderr == APPROVAL && stdout.is_empty()),
        "{label}: {err:?}"
    );
}

#[test]
fn agy_1_6_4_recoverable_read_file_tool_errors_are_accepted_on_clean_success() {
    let cases = [
        (
            "read_file",
            "declaring permissions: failed to parse path: hello.txt must be an absolute path: path is not absolute",
        ),
        (
            "read_file",
            "declaring permissions: failed to parse path: src/lib.rs must be an absolute path: path is not absolute\n",
        ),
        ("read_file", "path is a directory, not a file"),
        (
            "read_file",
            "invalid line range: StartLine 5 is greater than EndLine 2",
        ),
        ("read_file", "invalid StartLine 0: must be at least 1"),
        ("read_file", "invalid EndLine 0: must be at least 1"),
        (
            "read_file",
            "invalid ByteOffset: offset 999999 is beyond the content length (7438 bytes) of lines 1-154",
        ),
        ("read_file", "invalid ByteOffset -1: must be non-negative"),
        ("view_file", "path is a directory, not a file"),
        (
            "list_dir",
            "declaring permissions: failed to parse path: rel/dir must be an absolute path: path is not absolute",
        ),
    ];
    for (tool, message) in cases {
        let step = tool_step(&json!({
            "name": tool,
            "error": {"type": "TOOL_ERROR", "message": message}
        }));
        let out = ok_output(&[step, success_result(&json!([]))], "");
        let reply = read(&out, true).unwrap_or_else(|e| panic!("{tool} / {message}: {e:?}"));
        assert_eq!(
            reply.structured,
            Some(json!({"a": "ok"})),
            "{tool}: {message}"
        );
    }
}

#[test]
fn headless_read_file_denial_classifies_as_approval_without_leaking_paths() {
    let real_msg = "permission check failed for read_file \"/etc/shadow\": user denied permission for read_file(/etc/shadow)\nUse --allow";
    let real_stderr = r#"agy: no output produced — a tool required the "read_file" permission that headless mode cannot prompt for, so it was auto-denied."#;
    let step = tool_step(&json!({
        "name": "read_file",
        "error": {"type": "TOOL_ERROR", "message": real_msg}
    }));

    // Full agy 1.6.4 headless denial (tool_info.error + denied_actions + stderr).
    let full = ok_output(
        &[
            step.clone(),
            success_result(&json!([{"action": "read_file", "display_name": "ReadFile"}])),
        ],
        real_stderr,
    );
    assert_approval(&full, "full denial");

    // With denied_actions and empty stderr.
    let with_denied = ok_output(
        &[
            step.clone(),
            success_result(&json!([{"action": "read_file"}])),
        ],
        "",
    );
    assert_approval(&with_denied, "with denied_actions");

    // Without denied_actions and empty stderr.
    let without_denied = ok_output(&[step, success_result(&json!([]))], "");
    assert_approval(&without_denied, "without denied_actions");
}

#[test]
fn permission_error_phrases_and_types_classify_as_approval() {
    for info in [
        json!({
            "name": "read_file",
            "error": {"type": "TOOL_ERROR", "message": "permission check failed for read_file \"/etc/shadow\": blocked by policy"}
        }),
        json!({
            "name": "read_file",
            "error": {"type": "TOOL_ERROR", "message": "user denied permission for read_file(/etc/shadow)"}
        }),
        json!({
            "name": "read_file",
            "error": {"type": "TOOL_ERROR", "message": "read_file \"/etc/shadow\": permission denied"}
        }),
        json!({
            "name": "write_file",
            "error": {"type": "TOOL_ERROR", "message": "permission check failed for write_file \"/etc/shadow\": blocked"}
        }),
        json!({
            "name": "read_file",
            "error": {"type": "PERMISSION_DENIED", "message": "file does not exist"}
        }),
        json!({
            "name": "read_file",
            "error": {"type": "PERMISSION_REQUIRED", "message": "file does not exist"}
        }),
        json!({
            "name": "read_file",
            "error": {"type": "ACCESS_DENIED", "message": "file does not exist"}
        }),
        json!({
            "name": "read_file",
            "error": {"type": "APPROVAL_REQUIRED", "message": "file does not exist"}
        }),
        json!({
            "name": "read_file",
            "error": "permission denied for /etc/shadow"
        }),
    ] {
        let out = ok_output(&[tool_step(&info), success_result(&json!([]))], "");
        assert_approval(&out, &info.to_string());
    }
}

#[test]
fn uppercase_and_mixed_case_permission_denial_messages_classify_as_approval() {
    for info in [
        json!({
            "name": "read_file",
            "error": {
                "type": "TOOL_ERROR",
                "message": "Permission Check Failed for read_file \"/secret\": User Denied Permission"
            }
        }),
        json!({
            "name": "read_file",
            "error": {
                "type": "TOOL_ERROR",
                "message": "Permission Check Failed for read_file \"/secret\": blocked by policy"
            }
        }),
        json!({
            "name": "read_file",
            "error": {
                "type": "TOOL_ERROR",
                "message": "User Denied Permission for read_file(\"/secret\")"
            }
        }),
        json!({
            "name": "read_file",
            "error": {
                "type": "TOOL_ERROR",
                "message": "read_file \"/secret\": PERMISSION DENIED"
            }
        }),
        json!({
            "name": "read_file",
            "error": {
                "type": "TOOL_ERROR",
                "message": "PERMISSION DENIED"
            }
        }),
        json!({
            "name": "read_file",
            "error": "PERMISSION DENIED for /secret"
        }),
    ] {
        let out = ok_output(&[tool_step(&info), success_result(&json!([]))], "");
        assert_approval(&out, &info.to_string());
    }
}

#[test]
fn denied_actions_and_stderr_approval_precede_generic_tool_error() {
    let real_stderr = r#"agy: no output produced — a tool required the "read_file" permission that headless mode cannot prompt for, so it was auto-denied."#;
    let generic = tool_step(&json!({
        "name": "run_command",
        "error": {"type": "TOOL_ERROR", "message": "command exited with code 1"}
    }));
    let with_denied = ok_output(
        &[
            generic.clone(),
            success_result(&json!([{"action": "read_file"}])),
        ],
        "",
    );
    assert_approval(&with_denied, "generic tool error + denied_actions");

    let with_stderr = ok_output(&[generic, success_result(&json!([]))], real_stderr);
    assert_approval(&with_stderr, "generic tool error + stderr approval");
}

#[test]
fn permission_tool_error_precedes_earlier_tool_errors_without_denied_actions_or_stderr() {
    let generic = tool_step(&json!({
        "name": "run_command",
        "error": {"type": "TOOL_ERROR", "message": "command exited with code 1"}
    }));
    let recoverable = tool_step(&json!({
        "name": "read_file",
        "error": {
            "type": "TOOL_ERROR",
            "message": "declaring permissions: failed to parse path: hello.txt must be an absolute path: path is not absolute"
        }
    }));
    let denied = tool_step(&json!({
        "name": "read_file",
        "error": {
            "type": "TOOL_ERROR",
            "message": "permission check failed for read_file \"/secret\": user denied permission"
        }
    }));

    let generic_then_denied = ok_output(
        &[generic.clone(), denied.clone(), success_result(&json!([]))],
        "",
    );
    assert_approval(
        &generic_then_denied,
        "generic tool error followed by permission tool error",
    );

    let recoverable_then_denied = ok_output(
        &[recoverable, denied.clone(), success_result(&json!([]))],
        "",
    );
    assert_approval(
        &recoverable_then_denied,
        "recoverable read_file error followed by permission tool error",
    );

    let denied_then_generic = ok_output(&[denied, generic, success_result(&json!([]))], "");
    assert_approval(
        &denied_then_generic,
        "permission tool error followed by generic tool error",
    );
}

#[test]
fn recoverable_read_error_still_rejects_with_denied_actions_or_stderr_notice() {
    let relative = tool_step(&json!({
        "name": "read_file",
        "error": {
            "type": "TOOL_ERROR",
            "message": "declaring permissions: failed to parse path: hello.txt must be an absolute path: path is not absolute"
        }
    }));
    let with_denied = ok_output(
        &[
            relative.clone(),
            success_result(&json!([{"action": "read_file"}])),
        ],
        "",
    );
    assert_approval(&with_denied, "recoverable + denied_actions");

    let notice = r#"agy: no output produced — a tool required the "read_file" permission that headless mode cannot prompt for, so it was auto-denied."#;
    let with_stderr = ok_output(&[relative, success_result(&json!([]))], notice);
    assert_approval(&with_stderr, "recoverable + stderr notice");
}

#[test]
fn non_read_tools_and_near_miss_read_errors_remain_rejected() {
    let recoverable_messages = [
        "declaring permissions: failed to parse path: hello.txt must be an absolute path: path is not absolute",
        "path is a directory, not a file",
        "invalid line range: StartLine 5 is greater than EndLine 2",
        "invalid StartLine 0: must be at least 1",
        "invalid EndLine 0: must be at least 1",
        "invalid ByteOffset: offset 999999 is beyond the content length (7438 bytes) of lines 1-154",
    ];
    for tool in ["run_command", "write_file"] {
        let expected = format!("agy reported a tool error: {tool}");
        for message in recoverable_messages {
            let step = tool_step(&json!({
                "name": tool,
                "error": {"type": "TOOL_ERROR", "message": message}
            }));
            let out = ok_output(&[step, success_result(&json!([]))], "");
            let err = read(&out, true).unwrap_err();
            assert!(
                matches!(&err, AgentError::NoAnswer { stderr, stdout, .. }
                    if stderr == &expected && stdout.is_empty()),
                "{tool} / {message}: {err:?}"
            );
        }
    }

    for info in [
        json!({
            "name": "read_file",
            "error": {"type": "TOOL_ERROR", "message": "declaring permissions: failed to parse path: a\nb must be an absolute path: path is not absolute"}
        }),
        json!({
            "name": "read_file",
            "error": {"type": "TOOL_ERROR", "message": "declaring permissions: failed to parse path: a\rb must be an absolute path: path is not absolute"}
        }),
        json!({
            "name": "read_file",
            "error": {"type": "TOOL_ERROR", "message": "declaring permissions: failed to parse path: ../etc/shadow"}
        }),
        json!({
            "name": "read_file",
            "error": {"type": "TOOL_ERROR", "message": "hello.txt must be an absolute path: path is not absolute"}
        }),
        json!({
            "name": "read_file",
            "error": {"type": "TOOL_ERROR", "message": "invalid line range: StartLine 5\nsecond line"}
        }),
        json!({
            "name": "read_file",
            "error": {"type": "TOOL_ERROR", "message": "invalid ByteOffset: offset 1\rsecond line"}
        }),
        json!({
            "name": "read_file",
            "error": {"type": "INTERNAL_ERROR", "message": "file does not exist"}
        }),
        json!({
            "name": "read_file",
            "error": "file does not exist"
        }),
    ] {
        let out = ok_output(&[tool_step(&info), success_result(&json!([]))], "");
        let err = read(&out, true).unwrap_err();
        assert!(
            matches!(&err, AgentError::NoAnswer { stderr, stdout, .. }
                if stderr == "agy reported a tool error: read_file" && stdout.is_empty()),
            "{info}: {err:?}"
        );
    }
}

#[test]
fn benign_read_error_rejects_embedded_permission_denial_phrases() {
    for message in [
        "declaring permissions: failed to parse path: permission denied must be an absolute path: path is not absolute",
        "invalid line range: permission check failed",
        "invalid StartLine 0: user denied permission",
    ] {
        let info = json!({
            "name": "read_file",
            "error": {"type": "TOOL_ERROR", "message": message}
        });
        assert!(!benign_read_error(&info), "{message}");
    }
}
