//! `craft review run` against a provider that never stops refusing for its request rate (realm
//! @nick/craft, node #889): its tasks slow to one at a time, and past the pace's bound the run
//! stops INCOMPLETE naming the cause, resumable, at the width it kept.
#![cfg(unix)]
#![expect(
    clippy::unwrap_used,
    reason = "the fixture helpers fail the test loudly, like the tests they serve"
)]

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

fn git(dir: &Path, args: &[&str]) {
    let ok = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.com")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.com")
        .output()
        .unwrap();
    assert!(ok.status.success(), "git {args:?}");
}

/// A repository whose branch changes `src/lib.rs` over `origin/main`.
fn branch(code: &Path) {
    std::fs::create_dir_all(code.join("src")).unwrap();
    git(code, &["init", "-q", "-b", "main"]);
    std::fs::write(code.join("src/lib.rs"), "pub fn f() -> u8 { 0 }\n").unwrap();
    git(code, &["add", "."]);
    git(code, &["commit", "-qm", "init"]);
    git(code, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    std::fs::write(code.join("src/lib.rs"), "pub fn f() -> u8 { 1 }\n").unwrap();
    git(code, &["commit", "-qam", "feat: f"]);
}

/// `craft review run` on Codex stood in for by `script`, the first backoff wait `backoff_ms`: its
/// stdout and its events.
fn review_backing_off(
    script: &str,
    backoff_ms: &str,
) -> (Option<i32>, String, Vec<Value>, tempfile::TempDir) {
    let tmp = tempfile::tempdir().unwrap();
    let (code, home) = (tmp.path().join("repo"), tmp.path().join("home"));
    branch(&code);
    let host = tmp.path().join("codex");
    common::write_executable(&host, script).unwrap();
    let checkout = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let mut args = vec![
        "review",
        "run",
        "--backend",
        "codex",
        "--no-preflight",
        "--no-recall",
    ];
    args.extend(["--no-gate", "--depth", "light", "--base", "origin/main"]);
    args.extend(["--host-bin", host.to_str().unwrap(), "--cwd"]);
    args.extend([code.to_str().unwrap(), "--craft-root"]);
    args.push(checkout.to_str().unwrap());
    args.extend(["--events", "json", "--concurrency", "4"]);
    let out = Command::new(env!("CARGO_BIN_EXE_craft"))
        .args(&args)
        .env("HOME", &home)
        .env("CRAFT_CODE_GRAPH", "")
        // A millisecond's first backoff: the test does not sleep through the pace's waits.
        .env("CRAFT_PACE_BACKOFF_MS", backoff_ms)
        .env_remove("CLAUDE_PLUGIN_ROOT")
        .env_remove("CRAFT_ROOT")
        .output()
        .unwrap();
    let events = String::from_utf8_lossy(&out.stderr)
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let said = String::from_utf8_lossy(&out.stdout).into_owned();
    (out.status.code(), said, events, tmp)
}

/// [`review_backing_off`] with a millisecond's first backoff wait: no test sleeps through the
/// pace's waits.
fn review(script: &str) -> (Option<i32>, String, Vec<Value>, tempfile::TempDir) {
    review_backing_off(script, "1")
}

fn log_lines(events: &[Value]) -> Vec<&str> {
    events
        .iter()
        .filter(|e| e["type"] == "log")
        .filter_map(|e| e["line"].as_str())
        .collect()
}

#[test]
fn a_provider_that_keeps_refusing_for_its_rate_stops_the_run_naming_why_at_one_task() {
    let (code, said, events, _tmp) = review(
        "#!/bin/sh\ncat > /dev/null\necho 'ERROR: exceeded retry limit, last status: 429 Too Many Requests; retry after 0 s' >&2\nexit 1\n",
    );
    assert_eq!(code, Some(1), "{said}");
    assert!(
        said.contains("the provider kept refusing for its request rate: ERROR: exceeded retry limit, last status: 429 Too Many Requests; retry after 0 s"),
        "{said}"
    );
    assert!(
        said.contains("--run"),
        "the answer names how to resume: {said}"
    );
    // The pace's give-up is its own stop, not the account's usage limit (realm @nick/craft,
    // node #889), and is still resumed.
    assert!(!said.contains("usage limit"), "{said}");
    assert!(
        said.contains("Resume once the provider takes requests again: `craft review run"),
        "{said}"
    );
    let lines = log_lines(&events);
    assert!(
        lines.iter().any(|l| l.starts_with(
            "⏬ the host's model: the provider refused for its request rate (ERROR: exceeded retry limit, last status: 429 Too Many Requests; retry after 0 s)"
        )),
        "{lines:#?}"
    );
    // `CRAFT_PACE_BACKOFF_MS` set the first wait, a millisecond's half: the pace's own would say
    // a second or more.
    let first = lines.iter().find(|l| l.starts_with('⏬')).unwrap();
    assert!(first.ends_with("its next task starts in 0.0s"), "{first}");
    // The stream's stop names the rate too: a host's progress says it as it is.
    assert!(
        events.iter().any(|e| e["type"] == "usage_limit"
            && e["text"]
                .as_str()
                .is_some_and(|t| t.starts_with(craft_step::stop::RATE_GIVE_UP))),
        "{events:#?}"
    );
    let result = events.last().unwrap();
    assert_eq!(result["type"], "result");
    assert_eq!(result["verdict"], "INCOMPLETE");
    let run = PathBuf::from(result["run"].as_str().unwrap());
    let kept: Value =
        serde_json::from_str(&std::fs::read_to_string(run.join("host-pace.json")).unwrap())
            .unwrap();
    assert_eq!(kept["widths"][""], 1, "{kept}");
}

#[test]
fn a_failure_whose_progress_quotes_the_repository_s_rate_limit_code_is_an_ordinary_death() {
    // Codex's progress quotes the reviewed code; its own error line says something else.
    let script = concat!(
        "#!/bin/sh\ncat > /dev/null\n",
        "echo 'exec' >&2\n",
        "echo \"rg -n rate src in /repo succeeded:\" >&2\n",
        "echo 'src/net.rs:12:// back off on a rate limit: 429 Too Many Requests' >&2\n",
        "echo 'The retry path handles rate limits.' >&2\n",
        "echo 'ERROR: stream disconnected before completion' >&2\n",
        "exit 1\n"
    );
    let (code, said, events, _tmp) = review(script);
    assert_ne!(code, Some(0), "{said}");
    assert!(said.contains("died with no answer"), "{said}");
    assert!(!said.contains("kept refusing"), "{said}");
    let lines = log_lines(&events);
    assert!(
        !lines.iter().any(|l| l.contains("request rate")),
        "{lines:#?}"
    );
    let result = events.last().unwrap();
    assert_eq!(result["verdict"], "INCOMPLETE");
    let run = PathBuf::from(result["run"].as_str().unwrap());
    assert!(!run.join("host-pace.json").exists());
}

#[test]
fn the_first_backoff_wait_is_the_one_craft_pace_backoff_ms_sets() {
    // Refused once for the rate, then an ordinary failure: one wait, of 300 ms's half to its whole.
    let script = concat!(
        "#!/bin/sh\ncat > /dev/null\n",
        "if mkdir \"$0.refused\" 2>/dev/null; then\n",
        "  echo 'ERROR: exceeded retry limit, last status: 429 Too Many Requests' >&2; exit 1\n",
        "fi\n",
        "echo 'ERROR: stream disconnected before completion' >&2; exit 1\n"
    );
    let (_, said, events, _tmp) = review_backing_off(script, "300");
    let lines = log_lines(&events);
    let first = lines.iter().find(|l| l.starts_with('⏬'));
    let wait: f64 = first
        .and_then(|l| l.rsplit("starts in ").next())
        .and_then(|w| w.strip_suffix('s'))
        .and_then(|w| w.parse().ok())
        .unwrap_or_else(|| panic!("{lines:#?}\n{said}"));
    assert!((0.1..=0.3).contains(&wait), "{first:?}");
}
