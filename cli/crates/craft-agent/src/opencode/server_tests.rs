use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::json;

use super::read::{StartupOutput, await_url, parse_url};
use super::{
    CONFIG_PROJECT_DISABLE, DISABLE_PROJECT_CONFIG, PASSWORD_ENV, SERVER_PASSWORD_ENV, Server,
    ServerError,
};
use crate::opencode::OpenCode;
#[cfg(unix)]
use crate::process_group::tests::TURN;
use crate::{AgentBackend, AgentRequest, settle_stops};

// The workspace's one way to write an executable a test then runs (realm @nick/craft, node #489).
#[cfg(unix)]
#[path = "../../../../test-support/exe.rs"]
mod exe;

#[cfg(unix)]
fn write_script(dir: &Path, name: &str, body: &str) -> PathBuf {
    let path = dir.join(name);
    exe::write_executable(&path, &format!("#!/bin/sh\n{body}\n")).unwrap();
    path
}

#[cfg(target_os = "linux")]
fn pid_alive(pid: u32) -> bool {
    let stat = format!("/proc/{pid}/stat");
    let Ok(text) = std::fs::read_to_string(stat) else {
        return false;
    };
    // A zombie ("Z") is exited even if not yet reaped.
    !text
        .split_once(") ")
        .is_some_and(|(_, rest)| rest.starts_with('Z'))
}

#[test]
fn parse_url_extracts_anchored_loopback_urls_and_rejects_invalid_ones() {
    assert_eq!(
        parse_url("server listening on http://127.0.0.1:42421\n").as_deref(),
        Some("http://127.0.0.1:42421")
    );
    assert_eq!(
        parse_url("server listening on http://127.0.0.1:42421/\n").as_deref(),
        Some("http://127.0.0.1:42421")
    );
    assert_eq!(
        parse_url("\x1b[32mServer Listening On http://127.0.0.1:41234/\x1b[0m").as_deref(),
        Some("http://127.0.0.1:41234")
    );
    assert_eq!(
        parse_url(
            "ignoring listening on http://127.0.0.1:0 then listening on http://127.0.0.1:8080 ready"
        )
        .as_deref(),
        Some("http://127.0.0.1:8080")
    );
    for bad in [
        "Connected to MCP server at http://127.0.0.1:8765/mcp",
        "Background service at http://127.0.0.1:4096",
        "server listening on http://127.0.0.1:8765/mcp",
        "server listening on http://127.0.0.1:8765/api",
        "server listening on http://127.0.0.1:8765/?foo=1",
        "http://127.0.0.1:41234/",
        "server listening on http://127.0.0.1:0",
        "server listening on http://127.0.0.1:99999",
        "server listening on http://127.0.0.1:8080abc",
        "server listening on http://0.0.0.0:8080",
        "listening on :8080",
    ] {
        assert_eq!(parse_url(bad), None, "{bad}");
    }
}

#[tokio::test]
async fn await_url_preserves_partial_line_across_concurrent_stderr_line() {
    use tokio::io::AsyncWriteExt;

    let (mut out_tx, out_rx) = tokio::io::duplex(256);
    let (mut err_tx, err_rx) = tokio::io::duplex(256);

    let writer = tokio::spawn(async move {
        out_tx.write_all(b"server listening on ").await.unwrap();
        out_tx.flush().await.unwrap();
        tokio::time::sleep(Duration::from_millis(20)).await;
        err_tx.write_all(b"warming up plugins\n").await.unwrap();
        err_tx.flush().await.unwrap();
        tokio::time::sleep(Duration::from_millis(20)).await;
        out_tx.write_all(b"http://127.0.0.1:42429\n").await.unwrap();
        out_tx.flush().await.unwrap();
    });

    let mut output = StartupOutput::default();
    let bound = tokio::time::timeout(
        Duration::from_secs(5),
        await_url(out_rx, err_rx, &mut output),
    )
    .await
    .expect("await_url hung after partial stdout + stderr")
    .expect("await_url dropped partial stdout line");
    assert_eq!(bound.url, "http://127.0.0.1:42429");
    assert!(output.stderr.contains("warming up plugins"), "{output:?}");
    for drain in bound.drains {
        drain.abort();
    }
    writer.await.unwrap();
}

#[tokio::test]
async fn await_url_bounds_oversized_unterminated_line_and_still_reads_next_line() {
    use tokio::io::AsyncWriteExt;

    let (mut out_tx, out_rx) = tokio::io::duplex(4096);
    let (_err_tx, err_rx) = tokio::io::duplex(64);

    let writer = tokio::spawn(async move {
        let noise = vec![b'x'; 64 * 1024];
        out_tx.write_all(&noise).await.unwrap();
        out_tx
            .write_all(b"\nserver listening on http://127.0.0.1:42430\n")
            .await
            .unwrap();
        out_tx.flush().await.unwrap();
    });

    let mut output = StartupOutput::default();
    let bound = tokio::time::timeout(
        Duration::from_secs(5),
        await_url(out_rx, err_rx, &mut output),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(bound.url, "http://127.0.0.1:42430");
    assert!(output.stdout.len() <= 16 * 1024, "{}", output.stdout.len());
    for drain in bound.drains {
        drain.abort();
    }
    writer.await.unwrap();
}

#[cfg(unix)]
fn mock_server_script(dir: &Path) -> PathBuf {
    write_script(
        dir,
        "opencode",
        r#"if [ "$1" = "serve" ]; then
  printf '%s\n' "$*" > serve-argv.txt
  printf '%s|%s|%s|%s|%s|%s\n' \
    "$OPENCODE_CONFIG_PROJECT_DISABLE" \
    "$OPENCODE_DISABLE_PROJECT_CONFIG" \
    "$CRAFT_RETRO_HOOK" \
    "$CLAUDE_PLUGIN_ROOT" \
    "$OPENCODE_PASSWORD" \
    "$OPENCODE_SERVER_PASSWORD" > serve-env.txt
  printf 'server listening on http://127.0.0.1:42421\n'
  exec sleep 60
fi
printf '%s | %s | %s\n' "$*" "$OPENCODE_CONFIG_PROJECT_DISABLE" "$OPENCODE_PASSWORD" >> client-calls.txt
case "$1 $2" in
  'debug agents') echo '[{"id":"review-task"}]' ;;
  'debug config') echo '[{"type":"document","info":{"model":"p/m"}}]' ;;
  'session delete') exit 0 ;;
  run*)
    cat > /dev/null
    printf '%s\n' '{"type":"step_start","sessionID":"ses_ephemeral","part":{}}'
    printf '%s\n' '{"type":"text","sessionID":"ses_ephemeral","part":{"id":"a","text":"```craft-answer\n{\"ok\":true}\n```"}}'
    ;;
  *) exit 9 ;;
esac"#,
    )
}

#[cfg(unix)]
#[tokio::test]
async fn server_starts_passes_flags_to_every_command_and_shuts_down_cleanly() {
    let dir = tempfile::tempdir().unwrap();
    let script = mock_server_script(dir.path());

    let extra_env = vec![("CLAUDE_PLUGIN_ROOT".to_owned(), "/plugin-root".to_owned())];
    let server = Server::start(&script, dir.path(), &extra_env, Duration::from_secs(5))
        .await
        .unwrap();
    assert_eq!(server.url(), "http://127.0.0.1:42421");
    let pid = server.pid().unwrap();

    let serve_argv = std::fs::read_to_string(dir.path().join("serve-argv.txt")).unwrap();
    assert_eq!(serve_argv.trim(), "serve --hostname 127.0.0.1 --port 0");

    let serve_env = std::fs::read_to_string(dir.path().join("serve-env.txt")).unwrap();
    let parts: Vec<&str> = serve_env.trim().split('|').collect();
    assert_eq!(parts.len(), 6, "{serve_env}");
    assert_eq!(parts[0], "1", "{CONFIG_PROJECT_DISABLE}");
    assert_eq!(parts[1], "1", "{DISABLE_PROJECT_CONFIG}");
    assert_eq!(parts[2], "0", "CRAFT_RETRO_HOOK");
    assert_eq!(parts[3], "/plugin-root", "CLAUDE_PLUGIN_ROOT");
    assert!(!parts[4].is_empty(), "{PASSWORD_ENV}");
    assert_eq!(parts[4], parts[5], "{SERVER_PASSWORD_ENV}");
    let pw = parts[4].to_owned();

    let mut oc_env = extra_env;
    oc_env.extend(server.client_env());
    let oc = OpenCode {
        command: script,
        timeout: Duration::from_secs(10),
        env: oc_env,
        delete_session: true,
        server: Some(server.url().to_owned()),
    };

    assert!(
        oc.said(&["debug", "agents"], dir.path(), Duration::from_secs(5))
            .await
            .is_some()
    );
    assert!(
        oc.said(&["debug", "config"], dir.path(), Duration::from_secs(5))
            .await
            .is_some()
    );
    let reply = oc
        .run(&AgentRequest {
            label: "t".into(),
            agent: Some("review-task".into()),
            prompt: "hi".into(),
            model: None,
            thinking: None,
            schema: None,
            allowed_tools: Vec::new(),
            cwd: dir.path().to_path_buf(),
            needs_skills: false,
            extra_read_files: Vec::new(),
            extra_read_dirs: Vec::new(),
        })
        .await
        .unwrap();
    assert_eq!(reply.structured, Some(json!({"ok": true})));

    let calls = std::fs::read_to_string(dir.path().join("client-calls.txt")).unwrap();
    let lines: Vec<&str> = calls.lines().collect();
    assert_eq!(
        lines,
        [
            format!("debug agents --server http://127.0.0.1:42421 | 1 | {pw}"),
            format!("debug config --server http://127.0.0.1:42421 | 1 | {pw}"),
            format!(
                "run --format json --agent review-task --server http://127.0.0.1:42421 | 1 | {pw}"
            ),
            format!("session delete ses_ephemeral --server http://127.0.0.1:42421 | 1 | {pw}"),
        ]
    );

    server.shutdown().await;
    assert_eq!(server.pid(), None);
    #[cfg(target_os = "linux")]
    assert!(
        !pid_alive(pid),
        "server pid {pid} still alive after shutdown"
    );
    let _ = pid;
}

#[cfg(unix)]
#[tokio::test]
async fn dropping_server_without_shutdown_terminates_process() {
    let _turn = TURN.lock().await;
    let dir = tempfile::tempdir().unwrap();
    let script = write_script(
        dir.path(),
        "opencode",
        "printf 'server listening on http://127.0.0.1:42422\\n'\nexec sleep 60",
    );
    let server = Server::start(&script, dir.path(), &[], Duration::from_secs(5))
        .await
        .unwrap();
    let pid = server.pid().unwrap();
    drop(server);
    tokio::task::spawn_blocking(settle_stops).await.unwrap();
    #[cfg(target_os = "linux")]
    assert!(!pid_alive(pid), "server pid {pid} lingered after drop");
    let _ = pid;
}

#[cfg(unix)]
#[tokio::test]
async fn early_server_exit_returns_diagnostic_with_stderr_without_hanging() {
    let dir = tempfile::tempdir().unwrap();
    let script = write_script(
        dir.path(),
        "opencode",
        "echo 'bind failed: address in use' >&2\nexit 17",
    );
    let err = Server::start(&script, dir.path(), &[], Duration::from_secs(5))
        .await
        .unwrap_err();
    assert!(
        matches!(&err, ServerError::ExitedEarly { code: Some(17), stderr, .. }
            if stderr.contains("bind failed: address in use")),
        "{err:?}"
    );
    assert!(
        err.to_string().contains("bind failed: address in use"),
        "{err}"
    );
}

#[cfg(unix)]
#[tokio::test]
async fn startup_timeout_kills_hung_server_cleanly() {
    let _turn = TURN.lock().await;
    let dir = tempfile::tempdir().unwrap();
    let script = write_script(
        dir.path(),
        "opencode",
        "echo $$ > pid.txt\necho 'still warming up' >&2\nexec sleep 60",
    );
    let err = Server::start(&script, dir.path(), &[], Duration::from_millis(250))
        .await
        .unwrap_err();
    assert!(
        matches!(&err, ServerError::TimedOut { stderr, .. } if stderr.contains("still warming up")),
        "{err:?}"
    );
    let pid: u32 = std::fs::read_to_string(dir.path().join("pid.txt"))
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    tokio::task::spawn_blocking(settle_stops).await.unwrap();
    #[cfg(target_os = "linux")]
    assert!(
        !pid_alive(pid),
        "hung server pid {pid} lingered after timeout"
    );
    let _ = pid;
}

#[cfg(unix)]
#[tokio::test]
async fn server_url_printed_on_stderr_is_accepted() {
    let dir = tempfile::tempdir().unwrap();
    let script = write_script(
        dir.path(),
        "opencode",
        "echo 'server listening on http://127.0.0.1:42423' >&2\nexec sleep 60",
    );
    let server = Server::start(&script, dir.path(), &[], Duration::from_secs(5))
        .await
        .unwrap();
    assert_eq!(server.url(), "http://127.0.0.1:42423");
    server.shutdown().await;
}

#[cfg(unix)]
#[tokio::test]
async fn post_startup_stdout_and_stderr_flood_is_drained_without_blocking_or_sigpipe() {
    let dir = tempfile::tempdir().unwrap();
    let done = dir.path().join("drained.txt");
    let script = write_script(
        dir.path(),
        "opencode",
        &format!(
            r"printf 'server listening on http://127.0.0.1:42424\n'
dd if=/dev/zero bs=1024 count=200 2>/dev/null | tr '\0' 'o'
printf '\n'
dd if=/dev/zero bs=1024 count=200 2>/dev/null | tr '\0' 'e' >&2
printf '\n' >&2
printf 'drained\n' > '{}'
exec sleep 60",
            done.display()
        ),
    );
    let server = Server::start(&script, dir.path(), &[], Duration::from_secs(5))
        .await
        .unwrap();
    assert_eq!(server.url(), "http://127.0.0.1:42424");
    let pid = server.pid().unwrap();

    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    while !done.exists() && tokio::time::Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(
        done.exists(),
        "post-startup stdout/stderr >128 KiB writes deadlocked or died on SIGPIPE"
    );
    #[cfg(target_os = "linux")]
    assert!(
        pid_alive(pid),
        "server pid {pid} exited unexpectedly after post-startup output flood"
    );
    server.shutdown().await;
    #[cfg(target_os = "linux")]
    assert!(!pid_alive(pid), "server pid {pid} lingered after shutdown");
    let _ = pid;
}

#[cfg(unix)]
#[tokio::test]
async fn each_server_gets_a_fresh_64_hex_char_password_from_os_csprng() {
    let dir = tempfile::tempdir().unwrap();
    let script = write_script(
        dir.path(),
        "opencode",
        "printf 'server listening on http://127.0.0.1:42425\\n'\nexec sleep 60",
    );
    let s1 = Server::start(&script, dir.path(), &[], Duration::from_secs(5))
        .await
        .unwrap();
    let s2 = Server::start(&script, dir.path(), &[], Duration::from_secs(5))
        .await
        .unwrap();
    let pw_of = |s: &Server| {
        s.client_env()
            .into_iter()
            .find_map(|(k, v)| (k == PASSWORD_ENV).then_some(v))
            .unwrap()
    };
    let (pw1, pw2) = (pw_of(&s1), pw_of(&s2));
    for pw in [&pw1, &pw2] {
        assert_eq!(
            pw.len(),
            64,
            "expected 32 random bytes as 64 hex chars: {pw}"
        );
        assert!(
            pw.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
            "expected lowercase hex: {pw}"
        );
    }
    assert_ne!(pw1, pw2, "two servers must not share a password");
    s1.shutdown().await;
    s2.shutdown().await;
}

#[cfg(unix)]
#[tokio::test]
async fn server_errors_scrub_password_and_opencode_debug_redacts_password_env() {
    let dir = tempfile::tempdir().unwrap();
    let script = write_script(
        dir.path(),
        "opencode",
        "printf 'leaked=%s\\n' \"$OPENCODE_PASSWORD\"\nprintf 'err=%s\\n' \"$OPENCODE_SERVER_PASSWORD\" >&2\nexit 19",
    );
    let err = Server::start(&script, dir.path(), &[], Duration::from_secs(5))
        .await
        .unwrap_err();
    let ServerError::ExitedEarly { stdout, stderr, .. } = &err else {
        panic!("expected ExitedEarly, got {err:?}");
    };
    assert_eq!(stdout, "leaked=<redacted>");
    assert_eq!(stderr, "err=<redacted>");

    let oc = OpenCode {
        env: vec![
            ("CLAUDE_PLUGIN_ROOT".into(), "/plugin".into()),
            (PASSWORD_ENV.into(), "super-secret-pw".into()),
            (SERVER_PASSWORD_ENV.into(), "super-secret-pw".into()),
        ],
        ..OpenCode::default()
    };
    let dbg = format!("{oc:?}");
    assert!(!dbg.contains("super-secret-pw"), "{dbg}");
    assert!(dbg.contains("<redacted>"), "{dbg}");
    assert!(dbg.contains("/plugin"), "{dbg}");
}
