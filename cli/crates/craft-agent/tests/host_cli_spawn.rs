//! The codex, pi and opencode backends against stand-in CLIs: shell scripts that answer as the real ones
//! do, or fail, or answer nothing.

mod common;
#[path = "host_cli_spawn/pi_documents.rs"]
mod pi_documents;
#[path = "host_cli_spawn/pi_failures.rs"]
mod pi_failures;
#[path = "host_cli_spawn/pi_lifecycle.rs"]
mod pi_lifecycle;

use std::path::{Path, PathBuf};
use std::time::Duration;

use craft_agent::codex::Codex;
use craft_agent::opencode::OpenCode;
use craft_agent::opencode::stream::said_once;
use craft_agent::pi::Pi;
use craft_agent::{AgentBackend, AgentError, AgentRequest, Spent, Usage};
use serde_json::json;

fn script(dir: &Path, name: &str, body: &str) -> std::io::Result<PathBuf> {
    let path = dir.join(name);
    common::write_executable(&path, &format!("#!/bin/sh\n{body}\n"))?;
    Ok(path)
}

fn request(cwd: &Path) -> AgentRequest {
    AgentRequest {
        label: "t".into(),
        agent: None,
        prompt: "the prompt".into(),
        model: None,
        thinking: None,
        schema: Some(
            json!({"type": "object", "required": ["a"], "properties": {"a": {"type": "string"}, "b": {"type": "string"}}}),
        ),
        allowed_tools: Vec::new(),
        cwd: cwd.to_path_buf(),
        needs_skills: true,
        extra_read_files: Vec::new(),
        extra_read_dirs: Vec::new(),
    }
}

fn codex(command: PathBuf) -> Codex {
    Codex {
        command,
        timeout: Duration::from_secs(10),
        env: vec![("CRAFT_TEST_ROOT".into(), "/root".into())],
    }
}

/// A stand-in codex that keeps its stdin, argv, environment and strict schema, then writes its
/// answer to the `-o` file.
const CODEX_ANSWERS: &str = r#"cat > stdin.txt; echo "$@" > argv.txt; echo "$CRAFT_TEST_ROOT" > env.txt
while [ $# -gt 0 ]; do case "$1" in --output-schema) cp "$2" schema.txt; shift;; -o) out="$2"; shift;; esac; shift; done
printf '{"a":"x","b":null}' > "$out""#;

#[tokio::test]
async fn codex_reads_the_prompt_on_stdin_and_its_answer_from_its_own_file() {
    let dir = tempfile::tempdir().unwrap();
    let reply = codex(script(dir.path(), "codex", CODEX_ANSWERS).unwrap())
        .run(&request(dir.path()))
        .await
        .unwrap();
    assert_eq!(reply.structured, Some(json!({"a": "x"})));
    let read = |f: &str| std::fs::read_to_string(dir.path().join(f)).unwrap();
    assert_eq!(read("stdin.txt"), "the prompt");
    assert_eq!(read("env.txt").trim(), "/root");
    assert!(read("argv.txt").starts_with("exec --ephemeral -s read-only --output-schema "));
    let schema: serde_json::Value = serde_json::from_str(&read("schema.txt")).unwrap();
    assert_eq!(schema["required"], json!(["a", "b"]));
}

#[tokio::test]
async fn a_task_subprocess_takes_no_retro_offer_from_the_session_start_hook() {
    let dir = tempfile::tempdir().unwrap();
    let body = format!("echo \"$CRAFT_RETRO_HOOK\" > retro.txt\n{CODEX_ANSWERS}");
    codex(script(dir.path(), "codex", &body).unwrap())
        .run(&request(dir.path()))
        .await
        .unwrap();
    let said = std::fs::read_to_string(dir.path().join("retro.txt")).unwrap();
    assert_eq!(
        said.trim(),
        "0",
        "CRAFT_RETRO_HOOK=0 on every task (realm @nick/craft, #658)"
    );
}

#[tokio::test]
async fn codex_failing_keeps_both_streams_and_a_clean_exit_with_no_file_is_no_answer() {
    let dir = tempfile::tempdir().unwrap();
    let failing = script(
        dir.path(),
        "codex",
        "echo out; echo 'Not logged in' >&2; exit 1",
    )
    .unwrap();
    let err = codex(failing).run(&request(dir.path())).await.unwrap_err();
    assert!(
        matches!(&err, AgentError::Quit { code: Some(1), stderr, stdout, .. } if stderr == "Not logged in" && stdout == "out"),
        "{err:?}"
    );
    let silent = script(dir.path(), "codex2", "cat > /dev/null; echo hm >&2").unwrap();
    let err = codex(silent).run(&request(dir.path())).await.unwrap_err();
    assert!(
        matches!(&err, AgentError::NoAnswer { stderr, .. } if stderr == "hm"),
        "{err:?}"
    );
}

fn pi(command: PathBuf) -> Pi {
    Pi {
        command,
        timeout: Duration::from_secs(10),
        env: Vec::new(),
    }
}

#[tokio::test]
async fn pi_takes_the_prompt_as_its_last_word_and_the_answer_from_what_it_printed() {
    let dir = tempfile::tempdir().unwrap();
    let body = r#"for a in "$@"; do last="$a"; done; printf '%s' "$last" > prompt.txt
printf 'Done.\n```craft-answer\n{"a": "y"}\n```\n'"#;
    let reply = pi(script(dir.path(), "pi", body).unwrap())
        .run(&request(dir.path()))
        .await
        .unwrap();
    assert_eq!(reply.structured, Some(json!({"a": "y"})));
    assert_eq!(
        std::fs::read_to_string(dir.path().join("prompt.txt")).unwrap(),
        "the prompt"
    );
}

#[tokio::test]
async fn pi_streams_large_prompt_over_stdin_without_deadlocking_on_large_output() {
    let dir = tempfile::tempdir().unwrap();
    // Write >75 KiB to stderr BEFORE reading stdin (>80 KiB): sequential stdin-write-then-wait
    // deadlocks against the 64 KiB Linux pipe buffer, while concurrent feed + drain finishes fast.
    let body = r#"dd if=/dev/zero bs=1024 count=80 2>/dev/null | tr '\0' 'e' >&2
cat > stdin.txt
printf 'Done.\n```craft-answer\n{"a": "big"}\n```\n'"#;
    let large_prompt = "prompt-line-payload\n".repeat(4500); // > 80 KiB (> ARGV_PROMPT_LIMIT and > 64 KiB pipe)
    assert!(large_prompt.len() > 80 * 1024);
    let mut req = request(dir.path());
    req.prompt.clone_from(&large_prompt);
    let reply = tokio::time::timeout(
        Duration::from_secs(5),
        pi(script(dir.path(), "pi-big", body).unwrap()).run(&req),
    )
    .await
    .expect("large piped stdin + large stderr must not deadlock")
    .unwrap();
    assert_eq!(reply.structured, Some(json!({"a": "big"})));
    assert_eq!(
        std::fs::read_to_string(dir.path().join("stdin.txt")).unwrap(),
        large_prompt
    );
}

#[tokio::test]
async fn pi_printing_no_object_is_no_answer_and_a_failure_keeps_its_words() {
    let dir = tempfile::tempdir().unwrap();
    let err = pi(script(dir.path(), "pi", "echo 'all done'; echo last >&2").unwrap())
        .run(&request(dir.path()))
        .await
        .unwrap_err();
    assert!(
        matches!(&err, AgentError::NoAnswer { stderr, spent, .. } if stderr == "last" && *spent == Spent::default()),
        "{err:?}"
    );
    // A JSON stream with no answer still spent what its assistant messages said (pi 1.7.0's form).
    let said = r#"echo '{"type":"message_end","message":{"role":"assistant","content":[{"type":"text","text":"all done"}],"usage":{"input":5,"output":6,"cacheRead":7,"cacheWrite":8,"reasoning":0,"totalTokens":26,"cost":{"total":0.5}}}}'"#;
    let err = pi(script(dir.path(), "pi3", said).unwrap())
        .run(&request(dir.path()))
        .await
        .unwrap_err();
    let AgentError::NoAnswer { spent, .. } = err else {
        panic!("{err:?}");
    };
    assert_eq!(
        spent,
        Spent {
            usage: Some(Usage {
                input: 5,
                output: 6,
                cache_read: 7,
                cache_write: 8
            }),
            cost_usd: Some(0.5)
        }
    );
    let err = pi(script(
        dir.path(),
        "pi2",
        "echo 'No API key found for x' >&2; exit 1",
    )
    .unwrap())
    .run(&request(dir.path()))
    .await
    .unwrap_err();
    assert!(
        matches!(&err, AgentError::Quit { stderr, .. } if stderr.starts_with("No API key found")),
        "{err:?}"
    );
}

fn opencode(command: PathBuf) -> OpenCode {
    // The session the stand-in makes is left alone: its `session delete` is another script's own,
    // and a test that watches the deletion builds its own.
    OpenCode {
        command,
        timeout: Duration::from_secs(10),
        env: Vec::new(),
        delete_session: false,
        server: None,
    }
}

#[tokio::test]
async fn opencode_reads_the_prompt_on_stdin_and_answers_from_its_last_steps_text() {
    let dir = tempfile::tempdir().unwrap();
    let body = r#"cat > stdin.txt; echo "$@" > argv.txt; pwd > cwd.txt
printf '%s\n' '{"type":"step_start","part":{}}'
printf '%s\n' '{"type":"text","part":{"id":"a","text":"```craft-answer\n{\"a\": \"early\"}\n```"}}'
printf '%s\n' '{"type":"step_finish","part":{"cost":0.5,"tokens":{"input":3,"output":2}}}'
printf '%s\n' '{"type":"step_start","part":{}}'
printf '%s\n' '{"type":"text","part":{"id":"b","text":"Done.\n```craft-answer\n{\"a\": \"z\"}\n```"}}'
printf '%s\n' '{"type":"step_finish","part":{"cost":0.25,"tokens":{"input":1,"output":1}}}'"#;
    let mut req = request(dir.path());
    req.agent = Some("review-task".into());
    let reply = opencode(script(dir.path(), "opencode", body).unwrap())
        .run(&req)
        .await
        .unwrap();
    assert_eq!(reply.structured, Some(json!({"a": "z"})));
    assert_eq!(reply.usage.and_then(|u| u.total()), Some(7));
    assert!((reply.cost_usd.unwrap() - 0.75).abs() < 1e-9);
    let read = |f: &str| std::fs::read_to_string(dir.path().join(f)).unwrap();
    assert_eq!(read("stdin.txt"), "the prompt");
    assert_eq!(
        read("argv.txt").trim(),
        "run --format json --agent review-task"
    );
    assert_eq!(
        Path::new(read("cwd.txt").trim()).canonicalize().unwrap(),
        dir.path().canonicalize().unwrap()
    );
}

/// A stand-in opencode whose `run` names a session and whose `session delete` records what it was
/// asked to delete, so a test can see the deletion.
const OPENCODE_DELETES: &str = r#"if [ "$1" = "session" ] && [ "$2" = "delete" ]; then
  echo "$3" >> deleted.txt; exit 0
fi
# `run` takes flags before its message, so read those, never $1, for what this process was asked.
run=no
for arg in "$@"; do [ "$arg" = "run" ] && run=yes; done
[ "$run" = yes ] || exit 0
cat > /dev/null
printf '%s\n' '{"type":"step_start","sessionID":"ses_made_by_the_run","part":{}}'
printf '%s\n' '{"type":"text","sessionID":"ses_made_by_the_run","part":{"id":"a","text":"```craft-answer\n{\"a\": \"z\"}\n```"}}'"#;

#[tokio::test]
async fn opencode_deletes_the_session_its_run_made_once_it_read_the_answer() {
    let dir = tempfile::tempdir().unwrap();
    let backend = OpenCode {
        command: script(dir.path(), "opencode", OPENCODE_DELETES).unwrap(),
        timeout: Duration::from_secs(10),
        env: Vec::new(),
        delete_session: true,
        server: None,
    };
    backend.run(&request(dir.path())).await.unwrap();
    let deleted = std::fs::read_to_string(dir.path().join("deleted.txt")).unwrap();
    assert_eq!(deleted.trim(), "ses_made_by_the_run");
}

#[tokio::test]
async fn opencode_deletes_the_session_of_a_run_that_gave_no_answer() {
    let dir = tempfile::tempdir().unwrap();
    // A clean exit with an error event and no answer: `AgentError::Quit`, whose spend is kept.
    let failing = r#"if [ "$1" = "session" ] && [ "$2" = "delete" ]; then
  echo "$3" >> deleted.txt; exit 0
fi
cat > /dev/null
printf '%s\n' '{"type":"error","sessionID":"ses_of_the_failing_run","error":{"type":"provider.no-route","message":"no route"}}'"#;
    let backend = OpenCode {
        command: script(dir.path(), "opencode", failing).unwrap(),
        timeout: Duration::from_secs(10),
        env: Vec::new(),
        delete_session: true,
        server: None,
    };
    let err = backend.run(&request(dir.path())).await.unwrap_err();
    assert!(
        matches!(
            &err,
            AgentError::Quit { marks, .. }
                if marks == &[craft_agent::opencode::stream::Marks {
                    status: None,
                    kind: "provider.no-route".into(),
                    page: false,
                }]
        ),
        "{err:?}"
    );
    let deleted = std::fs::read_to_string(dir.path().join("deleted.txt")).unwrap();
    assert_eq!(deleted.trim(), "ses_of_the_failing_run");
}

#[tokio::test]
async fn opencode_keeps_the_session_when_asked_not_to_delete_it() {
    let dir = tempfile::tempdir().unwrap();
    let backend = OpenCode {
        command: script(dir.path(), "opencode", OPENCODE_DELETES).unwrap(),
        timeout: Duration::from_secs(10),
        env: Vec::new(),
        delete_session: false,
        server: None,
    };
    backend.run(&request(dir.path())).await.unwrap();
    assert!(
        !dir.path().join("deleted.txt").exists(),
        "no session delete was asked"
    );
}

#[tokio::test]
async fn opencode_error_events_are_its_words_and_no_block_is_no_answer() {
    let dir = tempfile::tempdir().unwrap();
    let failing = r#"cat > /dev/null; echo '{"type":"error","error":{"type":"unknown","message":"Agent not found: \"x\""}}'; exit 1"#;
    let err = opencode(script(dir.path(), "opencode", failing).unwrap())
        .run(&request(dir.path()))
        .await
        .unwrap_err();
    assert!(
        matches!(&err, AgentError::Quit { code: Some(1), stdout, errors, .. } if stdout == "Agent not found: \"x\"" && errors == &["Agent not found: \"x\""]),
        "{err:?}"
    );
    assert_eq!(
        err.to_string(),
        "exited with Some(1): Agent not found: \"x\""
    );
    let clean_error = r#"cat > /dev/null; echo '{"type":"error","error":{"message":"You have hit your usage limit, resets 5pm"}}'"#;
    let err = opencode(script(dir.path(), "opencode2", clean_error).unwrap())
        .run(&request(dir.path()))
        .await
        .unwrap_err();
    assert!(
        matches!(&err, AgentError::Quit { code: Some(0), stdout, .. } if stdout.contains("usage limit")),
        "{err:?}"
    );
    let silent = r#"cat > /dev/null; echo '{"type":"text","part":{"id":"a","text":"all done"}}'; echo hm >&2"#;
    let err = opencode(script(dir.path(), "opencode3", silent).unwrap())
        .run(&request(dir.path()))
        .await
        .unwrap_err();
    assert!(
        matches!(&err, AgentError::NoAnswer { stderr, stdout, spent } if stderr == "hm" && stdout == "all done" && *spent == Spent::default()),
        "{err:?}"
    );
    // A run with no answer still spent what its steps said (the `step_finish` form of opencode 2.4.3).
    let spent = r#"cat > /dev/null; echo '{"type":"text","part":{"id":"a","text":"all done"}}'; echo '{"type":"step_finish","part":{"type":"step-finish","reason":"stop","cost":0.25,"tokens":{"input":1,"output":2,"reasoning":1,"cache":{"read":3,"write":4}}}}'"#;
    let err = opencode(script(dir.path(), "opencode4", spent).unwrap())
        .run(&request(dir.path()))
        .await
        .unwrap_err();
    let AgentError::NoAnswer { spent, .. } = err else {
        panic!("{err:?}");
    };
    assert_eq!(
        spent,
        Spent {
            usage: Some(Usage {
                input: 1,
                output: 3,
                cache_read: 3,
                cache_write: 4
            }),
            cost_usd: Some(0.25)
        }
    );
}

/// A run whose tool uses opencode refused: the observed 2.4.3 stream (realm @nick/craft, node #857).
const DENIED_RUN: &str = include_str!("../src/opencode/fixtures/denied-2.4.3.jsonl");

#[tokio::test]
async fn opencode_refusing_the_tool_uses_of_a_run_with_no_answer_is_a_denial_not_no_answer() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("denied.jsonl"), DENIED_RUN).unwrap();
    // Printed twice: a refusal met again is named once.
    let file = dir.path().join("denied.jsonl");
    let body = format!("cat > /dev/null; cat '{0}' '{0}'", file.display());
    let err = opencode(script(dir.path(), "opencode", &body).unwrap())
        .run(&request(dir.path()))
        .await
        .unwrap_err();
    assert!(
        matches!(&err, AgentError::Denied { denials, looked: true, cwd, stdout, .. }
            if denials.len() == 4 && said_once(denials) == [
            "external_directory for /work/outside/note.txt",
            "external_directory for /home/user/.craft/runs/cli/1796230324-816816/tasks/dimension-1-rust-contracts.md",
        ] && cwd == dir.path() && stdout.starts_with("Neither file could be read.")),
        "{err:?}"
    );
    assert_eq!(
        err.to_string(),
        "gave no answer; the host denied external_directory for /work/outside/note.txt; external_directory for /home/user/.craft/runs/cli/1796230324-816816/tasks/dimension-1-rust-contracts.md"
    );
    // Denied, it still spent what its steps said: both printings' steps, as the stream reads them.
    let twice = craft_agent::opencode::stream::read(&format!("{DENIED_RUN}{DENIED_RUN}"));
    let AgentError::Denied { spent, .. } = err else {
        panic!("{err:?}");
    };
    assert!(twice.usage.is_some());
    assert_eq!(
        *spent,
        Spent {
            usage: twice.usage,
            cost_usd: twice.cost_usd
        }
    );
}

/// A run with no answer whose other tool uses went through says so beside its refusals: its
/// caller judges whether the refusal kept it from looking (realm @nick/craft, node #857).
#[tokio::test]
async fn opencode_refusing_one_tool_use_of_a_run_that_looked_elsewhere_says_it_looked() {
    let dir = tempfile::tempdir().unwrap();
    let body = r#"cat > /dev/null
printf '%s\n' '{"type":"step_start","part":{}}'
printf '%s\n' '{"type":"tool_use","part":{"tool":"read","state":{"status":"completed","input":{"path":"/repo/a.rs"}}}}'
printf '%s\n' '{"type":"tool_use","part":{"tool":"read","state":{"status":"error","input":{"path":"/x"},"error":"Permission denied: external_directory"}}}'
printf '%s\n' '{"type":"text","part":{"id":"a","text":"Out of turns."}}'
echo 'warn: slow' >&2"#;
    let err = opencode(script(dir.path(), "opencode", body).unwrap())
        .run(&request(dir.path()))
        .await
        .unwrap_err();
    assert!(
        matches!(&err, AgentError::Denied { denials, looked: true, stderr, stdout, .. }
            if said_once(denials) == ["external_directory for /x"]
                && stderr == "warn: slow" && stdout == "Out of turns."),
        "{err:?}"
    );
}

#[tokio::test]
async fn opencode_answering_despite_a_refused_tool_use_keeps_its_answer_and_lists_the_refusal() {
    let dir = tempfile::tempdir().unwrap();
    let body = r#"cat > /dev/null
printf '%s\n' '{"type":"step_start","part":{}}'
printf '%s\n' '{"type":"tool_use","part":{"tool":"read","state":{"status":"error","input":{"path":"/x"},"error":"Permission denied: external_directory"}}}'
printf '%s\n' '{"type":"tool_use","part":{"tool":"read","state":{"status":"error","input":{"path":"/x"},"error":"Permission denied: external_directory"}}}'
printf '%s\n' '{"type":"text","part":{"id":"a","text":"```craft-answer\n{\"a\": \"z\"}\n```"}}'"#;
    let reply = opencode(script(dir.path(), "opencode", body).unwrap())
        .run(&request(dir.path()))
        .await
        .unwrap();
    assert_eq!(reply.structured, Some(json!({"a": "z"})));
    assert_eq!(reply.denials, ["read(/x)", "read(/x)"]);
}

#[tokio::test]
async fn opencode_refusing_a_tool_use_of_a_failed_run_is_still_its_failure() {
    let dir = tempfile::tempdir().unwrap();
    let body = r#"cat > /dev/null
printf '%s\n' '{"type":"tool_use","part":{"tool":"read","state":{"status":"error","input":{"path":"/x"},"error":"Permission denied: external_directory"}}}'
echo '{"type":"error","error":{"message":"You have hit your usage limit, resets 5pm"}}'"#;
    let err = opencode(script(dir.path(), "opencode", body).unwrap())
        .run(&request(dir.path()))
        .await
        .unwrap_err();
    assert!(
        matches!(&err, AgentError::Quit { stdout, .. } if stdout.contains("usage limit")),
        "{err:?}"
    );
}

#[tokio::test]
async fn pi_json_stream_gives_the_final_answer_and_the_model_that_answered() {
    let dir = tempfile::tempdir().unwrap();
    let body = r#"cat <<'JSON'
{"type":"message_end","message":{"role":"assistant","provider":"p","model":"m","stopReason":"toolUse","content":[{"type":"text","text":"looking"}]}}
{"type":"message_end","message":{"role":"assistant","provider":"p","model":"m","stopReason":"stop","content":[{"type":"text","text":"Done.\n```craft-answer\n{\"a\": \"y\"}\n```"}]}}
JSON"#;
    let reply = pi(script(dir.path(), "pi", body).unwrap())
        .run(&request(dir.path()))
        .await
        .unwrap();
    assert_eq!(reply.structured, Some(json!({"a": "y"})));
    assert_eq!(reply.identity.unwrap().models, ["p/m"]);
}

fn pi_message(text: &str) -> String {
    json!({"type":"message_end","message":{
        "role":"assistant", "provider":"p", "model":"m", "stopReason":"stop",
        "content":[{"type":"text","text":text}],
        "usage":{"input":5,"output":6,"cost":{"total":0.5}}
    }})
    .to_string()
}

async fn pi_printing(stdout: &str) -> Result<craft_agent::AgentReply, AgentError> {
    let dir = tempfile::tempdir()?;
    let body = format!("cat <<'OUT'\n{stdout}\nOUT");
    pi(script(dir.path(), "pi", &body)?)
        .run(&request(dir.path()))
        .await
}

async fn check_pi_pages(output: fn(&str) -> String, tokens: Option<u64>) {
    let nested = format!("<html>\n<script>\n{}\n</script></html>", pi_message("{}"));
    for page in [
        r#"<html><script>window.config={"challenge":true}</script></html>"#,
        "<html>\n<script>window.config={\"challenge\":true}</script>\n</html>",
        " \u{feff}\r\n<HtmL lang=en>\r\n<script>\r\n{\"challenge\":true}\r\n</script></html>",
        "<!DocType html>\n```craft-answer\n{\"a\":\"private\"}\n```",
        "\u{feff}\n<html>private</html>",
        "<html>denied</html><script>\nprivate-marker\n</script>",
        &nested,
    ] {
        let result = pi_printing(&output(page)).await;
        assert!(
            matches!(&result, Err(AgentError::Quit { code: Some(0), stdout, stderr, errors, marks, spent })
                if stdout == "a proxy returned a page" && stderr.is_empty() && errors.is_empty()
                    && marks.is_empty() && spent.usage.and_then(|u| u.total()) == tokens),
            "{page}: {result:?}"
        );
    }
}

#[tokio::test]
async fn pi_rejects_json_in_a_raw_page() {
    check_pi_pages(str::to_owned, None).await;
}

#[tokio::test]
async fn pi_rejects_json_in_a_final_assistant_page() {
    check_pi_pages(pi_message, Some(11)).await;
}

#[tokio::test]
async fn pi_keeps_an_answer_quoting_html() {
    let answer = json!({"a":"<!doctype html><html><script>{\"challenge\":true}</script></html>"});
    let bare = pi_printing(&answer.to_string()).await.unwrap();
    assert_eq!(bare.structured.as_ref(), Some(&answer));
    for text in [
        format!("```craft-answer\n{answer}\n```\nExample: {{}}"),
        format!("<html-parser> {{}} then {answer}"),
        format!("<!doctypex> {answer}"),
    ] {
        let reply = pi_printing(&pi_message(&text)).await.unwrap();
        assert_eq!(reply.structured.as_ref(), Some(&answer));
        assert_eq!(reply.text, Some(text));
        assert_eq!(reply.identity.unwrap().models, ["p/m"]);
        assert_eq!(reply.usage.unwrap().total(), Some(11));
        assert_eq!(reply.cost_usd, Some(0.5));
    }
}

#[tokio::test]
async fn pi_plain_text_even_with_an_html_example_is_no_answer() {
    for text in ["OK", "Example: <html>sample</html>"] {
        for out in [text.to_owned(), pi_message(text)] {
            assert!(matches!(
                pi_printing(&out).await,
                Err(AgentError::NoAnswer { .. })
            ));
        }
    }
}

#[tokio::test]
async fn pi_json_stream_ending_in_an_error_is_a_failure_with_pis_words_despite_exit_zero() {
    let dir = tempfile::tempdir().unwrap();
    for (reason, said) in [
        ("error", "You have hit your usage limit"),
        ("aborted", "pi stopped: aborted"),
        ("length", "pi stopped: length"),
    ] {
        let message = if reason == "error" {
            format!(r#","errorMessage":"{said}""#)
        } else {
            String::new()
        };
        // A tool result quoting limit wording must not read as pi's own words.
        let body = format!(
            r#"echo 'pi own stderr' >&2
cat <<'JSON'
{{"type":"tool_execution_end","result":{{"content":[{{"type":"text","text":"You have hit your usage limit (quoted from a file)"}}]}}}}
{{"type":"message_end","message":{{"role":"assistant","provider":"p","model":"m","stopReason":"{reason}"{message},"content":[{{"type":"text","text":"```craft-answer\n{{\"a\": \"partial\"}}\n```"}}]}}}}
JSON"#
        );
        let err = pi(script(dir.path(), &format!("pi-{reason}"), &body).unwrap())
            .run(&request(dir.path()))
            .await
            .unwrap_err();
        assert!(
            matches!(&err, AgentError::Quit { stderr, stdout, errors, .. }
                if stderr == "pi own stderr" && stdout == said && errors == &[said]),
            "{reason}: {err:?}"
        );
    }
}

#[tokio::test]
async fn pi_failing_exit_in_json_mode_keeps_only_its_own_words_not_the_stream() {
    let dir = tempfile::tempdir().unwrap();
    let body = r#"cat <<'JSON'
{"type":"tool_execution_end","result":{"content":[{"type":"text","text":"usage limit resets at noon (quoted)"}]}}
{"type":"message_end","message":{"role":"assistant","provider":"p","model":"m","stopReason":"stop","content":[{"type":"text","text":"half"}]}}
JSON
echo 'boom' >&2; exit 3"#;
    let err = pi(script(dir.path(), "pi", body).unwrap())
        .run(&request(dir.path()))
        .await
        .unwrap_err();
    assert!(
        matches!(&err, AgentError::Quit { code: Some(3), stderr, stdout, errors, .. }
            if stderr == "boom" && stdout == "half" && errors.is_empty()),
        "{err:?}"
    );
}

#[tokio::test]
async fn pi_failing_exit_whose_stream_ends_in_an_error_keeps_pis_error_not_the_partial_text() {
    let dir = tempfile::tempdir().unwrap();
    let body = r#"cat <<'JSON'
{"type":"message_end","message":{"role":"assistant","provider":"p","model":"m","stopReason":"error","errorMessage":"You have hit your usage limit","content":[{"type":"text","text":"partial text"}]}}
JSON
exit 1"#;
    let err = pi(script(dir.path(), "pi", body).unwrap())
        .run(&request(dir.path()))
        .await
        .unwrap_err();
    assert!(
        matches!(&err, AgentError::Quit { code: Some(1), stdout, errors, .. }
            if stdout == "You have hit your usage limit"
                && errors == &["You have hit your usage limit"]),
        "{err:?}"
    );
}

#[tokio::test]
async fn pi_failing_exit_with_no_event_keeps_what_it_printed_as_its_error() {
    let dir = tempfile::tempdir().unwrap();
    let body = "echo 'Error: 429 Too Many Requests'\nexit 1";
    let err = pi(script(dir.path(), "pi", body).unwrap())
        .run(&request(dir.path()))
        .await
        .unwrap_err();
    assert!(
        matches!(&err, AgentError::Quit { code: Some(1), stdout, errors, .. }
            if stdout == "Error: 429 Too Many Requests"
                && errors == &["Error: 429 Too Many Requests"]),
        "{err:?}"
    );
}

/// A run that failed after its steps spent still says what they spent: opencode's error event on a
/// clean exit (its rate refusal's form) and pi's failed final message, each in the host's own
/// form (opencode 2.4.3's `step_finish`, pi 1.7.0's `message_end` usage).
#[tokio::test]
async fn a_run_that_failed_after_spending_keeps_its_spend() {
    let dir = tempfile::tempdir().unwrap();
    let body = r#"cat > /dev/null
echo '{"type":"step_finish","part":{"type":"step-finish","reason":"stop","cost":0.25,"tokens":{"input":1,"output":2,"reasoning":1,"cache":{"read":3,"write":4}}}}'
echo '{"type":"error","error":{"type":"provider.rate","message":"Rate limit exceeded"}}'"#;
    let err = opencode(script(dir.path(), "opencode", body).unwrap())
        .run(&request(dir.path()))
        .await
        .unwrap_err();
    let AgentError::Quit { spent, .. } = err else {
        panic!("{err:?}");
    };
    assert_eq!(
        *spent,
        Spent {
            usage: Some(Usage {
                input: 1,
                output: 3,
                cache_read: 3,
                cache_write: 4
            }),
            cost_usd: Some(0.25)
        }
    );
    let body = r#"cat <<'JSON'
{"type":"message_end","message":{"role":"assistant","stopReason":"error","errorMessage":"429 Too Many Requests","content":[],"usage":{"input":5,"output":6,"cacheRead":7,"cacheWrite":8,"reasoning":0,"totalTokens":26,"cost":{"total":0.5}}}}
JSON"#;
    let err = pi(script(dir.path(), "pi", body).unwrap())
        .run(&request(dir.path()))
        .await
        .unwrap_err();
    let AgentError::Quit { spent, .. } = err else {
        panic!("{err:?}");
    };
    assert_eq!(
        *spent,
        Spent {
            usage: Some(Usage {
                input: 5,
                output: 6,
                cache_read: 7,
                cache_write: 8
            }),
            cost_usd: Some(0.5)
        }
    );
}
