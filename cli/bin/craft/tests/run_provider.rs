//! `craft review run` against a provider that refuses for the account's balance, and the error a
//! host reported for a task reaching its failure (realm @nick/craft, node #639): the run stops
//! INCOMPLETE naming the cause, resumable; the same words in the agent's own output are an
//! ordinary death; `review submit --host-error` names the host's error in the task's failure.
#![cfg(unix)]
#![expect(
    clippy::unwrap_used,
    reason = "the fixture helpers fail the test loudly, like the tests they serve"
)]

mod common;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::{Value, json};

/// codex-cli 0.172.0's own line for a provider's 402 (observed against a stand-in provider).
const CODEX_402: &str = "ERROR: unexpected status 402 Payment Required: Insufficient Balance, url: http://127.0.0.1:18402/v1/responses";
const BALANCE: &str = "the provider refused for its account's balance or quota: ";
/// codex-cli 0.172.0's own line for a provider's 500, after its reconnects.
const CODEX_500: &str =
    "ERROR: We’re currently experiencing high demand, which may cause temporary errors.";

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

fn craft(home: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_craft"))
        .args(args)
        .env("HOME", home)
        .env("CRAFT_CODE_GRAPH", "")
        .env("CRAFT_PACE_BACKOFF_MS", "1")
        .env_remove("CLAUDE_PLUGIN_ROOT")
        .env_remove("CRAFT_ROOT")
        .output()
        .unwrap()
}

/// A review on a host CLI (`backend`) stood in for by a script, in `tmp`.
struct Review {
    tmp: tempfile::TempDir,
    backend: &'static str,
    /// Whether each model is tried before its first task, as a run is by default: off but where
    /// a test asks for it, so the stand-in sees only the tasks.
    preflight: bool,
}

impl Review {
    fn new() -> Self {
        Self::on("codex")
    }

    fn on(backend: &'static str) -> Self {
        let tmp = tempfile::tempdir().unwrap();
        branch(&tmp.path().join("repo"));
        Self {
            tmp,
            backend,
            preflight: false,
        }
    }

    /// The stand-in host: `script`, each call counted in `calls` first.
    fn host(&self, script: &str) {
        let count = format!("echo x >> '{}'\n", self.path("calls").display());
        let script = script.replacen('\n', &format!("\n{count}"), 1);
        common::write_executable(&self.path(self.backend), &script).unwrap();
    }

    fn path(&self, name: &str) -> PathBuf {
        self.tmp.path().join(name)
    }

    /// `craft review run`, on the run in `run` when given: its stdout and events.
    fn run(&self, run: Option<&str>) -> (Option<i32>, String, Vec<Value>) {
        let checkout = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let (host, code) = (self.path(self.backend), self.path("repo"));
        let mut args = vec!["review", "run", "--backend", self.backend, "--no-recall"];
        if !self.preflight {
            args.push("--no-preflight");
        }
        args.extend(["--no-gate", "--depth", "light", "--base", "origin/main"]);
        args.extend(["--host-bin", host.to_str().unwrap(), "--cwd"]);
        args.extend([code.to_str().unwrap(), "--craft-root"]);
        args.push(checkout.to_str().unwrap());
        args.extend(["--events", "json"]);
        if let Some(run) = run {
            args.extend(["--run", run]);
        }
        let out = craft(&self.path("home"), &args);
        let events = String::from_utf8_lossy(&out.stderr)
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        let said = String::from_utf8_lossy(&out.stdout).into_owned();
        (out.status.code(), said, events)
    }

    /// How many tasks the stand-in host was asked to run.
    fn calls(&self) -> usize {
        std::fs::read_to_string(self.path("calls"))
            .unwrap_or_default()
            .lines()
            .count()
    }
}

#[test]
fn a_provider_that_refuses_for_the_balance_stops_the_run_naming_why_and_it_resumes() {
    let review = Review::new();
    review.host(&format!(
        "#!/bin/sh\ncat > /dev/null\necho 'ERROR: Reconnecting... 1/5' >&2\necho '{CODEX_402}' >&2\nexit 1\n"
    ));
    let (code, said, events) = review.run(None);
    assert_eq!(code, Some(1), "{said}");
    assert!(said.contains(&format!("{BALANCE}{CODEX_402}")), "{said}");
    assert!(
        said.contains("--run"),
        "the answer names how to resume: {said}"
    );
    assert_eq!(review.calls(), 1, "no other task is started");
    let result = events.last().unwrap();
    assert_eq!(result["verdict"], "INCOMPLETE");
    let run = result["run"].as_str().unwrap().to_owned();
    let state: Value =
        serde_json::from_str(&std::fs::read_to_string(Path::new(&run).join("state.json")).unwrap())
            .unwrap();
    assert_eq!(
        state["stopped"]["cause"],
        json!("limit"),
        "{}",
        state["stopped"]
    );
    // Resumed while the account is still unpaid, the run hands its held task out again and stops
    // once more for the same cause.
    let (code, said, _) = review.run(Some(&run));
    assert_eq!(code, Some(1), "{said}");
    assert!(said.contains(&format!("{BALANCE}{CODEX_402}")), "{said}");
    assert_eq!(review.calls(), 2);
}

#[test]
fn the_same_words_in_the_agent_s_own_output_are_an_ordinary_death() {
    let script = concat!(
        "#!/bin/sh\ncat > /dev/null\n",
        "echo 'exec' >&2\n",
        "echo 'src/pay.rs:12: 402 Payment Required: Insufficient Balance' >&2\n",
        "echo 'ERROR: stream disconnected before completion' >&2\n",
        "exit 1\n"
    );
    let review = Review::new();
    review.host(script);
    let (code, said, events) = review.run(None);
    assert_ne!(code, Some(0), "{said}");
    assert!(said.contains("died with no answer"), "{said}");
    assert!(!said.contains(BALANCE), "{said}");
    assert_eq!(events.last().unwrap()["verdict"], "INCOMPLETE");
}

/// pi 1.7.0's failed final message for a provider's 500 (observed against a stand-in server).
const PI_500: &str = r#"500: {"message":"upstream exploded","type":"server_error"}"#;
const PI_500_EVENT: &str = r#"{"type":"message_end","message":{"role":"assistant","content":[],"stopReason":"error","errorMessage":"500: {\"message\":\"upstream exploded\",\"type\":\"server_error\"}"}}"#;

/// A review on `backend` whose correctness lens answers off its schema, so no round dies whole,
/// and whose other tasks fail with the host's own error `line`: each such task's failure names
/// `line` in the run's state and its report, and no prompt its retry is handed out with carries
/// it (realm @nick/craft, node #639).
fn named_but_never_prompted(backend: &'static str, script: &str, line: &str) {
    let review = Review::on(backend);
    review.host(script);
    let (_, said, events) = review.run(None);
    let run = PathBuf::from(events.last().unwrap()["run"].as_str().unwrap());
    let state: Value =
        serde_json::from_str(&std::fs::read_to_string(run.join("state.json")).unwrap()).unwrap();
    let failed = format!("no answer came back; its host reported: {line}");
    let tasks = state.get("tasks").and_then(Value::as_array).unwrap();
    assert!(
        tasks.iter().any(|t| t.get("error") == Some(&json!(failed))),
        "{backend}: {said}\n{tasks:?}"
    );
    let report = std::fs::read_to_string(run.join("report.md")).unwrap();
    assert!(report.contains(&failed), "{backend}: {report}");
    let mut retried = 0;
    for entry in std::fs::read_dir(run.join("tasks")).unwrap() {
        let prompt = std::fs::read_to_string(entry.unwrap().path()).unwrap_or_default();
        assert!(!prompt.contains(line), "{backend}: {prompt}");
        assert!(
            !prompt.contains("its host reported:"),
            "{backend}: {prompt}"
        );
        retried += usize::from(prompt.contains("its host reported an error"));
    }
    assert!(retried > 0, "{backend}: no retry was handed out");
}

#[test]
fn another_provider_error_is_named_in_the_record_and_never_in_a_prompt() {
    named_but_never_prompted(
        "codex",
        &format!(
            "#!/bin/sh\ninput=$(cat)\nprev=''; for a in \"$@\"; do [ \"$prev\" = -o ] && out=\"$a\"; prev=\"$a\"; done\ncase \"$input\" in *\"ASSIGNED LENS: **correctness**\"*) printf '{{}}' > \"$out\"; exit 0;; esac\necho 'exec' >&2\necho '{CODEX_500}' >&2\nexit 1\n"
        ),
        CODEX_500,
    );
    named_but_never_prompted(
        "pi",
        &format!(
            "#!/bin/sh\nfor a in \"$@\"; do msg=\"$a\"; done\nfile=$(printf '%s' \"$msg\" | sed -n 's/^Read the file \\([^ ]*\\) and do.*/\\1/p')\ninput=$(cat \"$file\")\ncase \"$input\" in *\"ASSIGNED LENS: **correctness**\"*) printf '```craft-answer\\n{{}}\\n```\\n'; exit 0;; esac\nprintf '%s\\n' '{PI_500_EVENT}'\nexit 0\n"
        ),
        PI_500,
    );
}

/// The prompt of the first task of a fresh review after one submit with `--host-error` naming it,
/// beside `extra`: the missing answer's failure it was handed out again with.
fn prompt_after_host_error(extra: &[&str]) -> (String, String) {
    let tmp = tempfile::tempdir().unwrap();
    let (code, home, run) = (
        tmp.path().join("repo"),
        tmp.path().join("home"),
        tmp.path().join("run"),
    );
    branch(&code);
    let mut args = vec!["review", "start", "--no-recall", "--no-gate", "--cwd"];
    args.extend([code.to_str().unwrap(), "--run-dir", run.to_str().unwrap()]);
    let out = craft(&home, &args);
    assert!(out.status.success(), "{out:?}");
    let first: Value = serde_json::from_slice(&out.stdout).unwrap();
    let id = first
        .pointer("/tasks/0/id")
        .and_then(Value::as_str)
        .unwrap()
        .to_owned();
    let reported = format!("{id}=provider.internal: upstream exploded");
    let none = tmp.path().join("none.json");
    std::fs::write(&none, "{}").unwrap();
    let mut args = vec!["review", "submit", "--run", run.to_str().unwrap()];
    args.extend(["--host-error", reported.as_str()]);
    for e in extra {
        args.push(if *e == "NONE" {
            none.to_str().unwrap()
        } else {
            e
        });
    }
    let out = craft(&home, &args);
    assert!(out.status.success(), "{out:?}");
    let next: Value = serde_json::from_slice(&out.stdout).unwrap();
    let task = next
        .get("tasks")
        .and_then(Value::as_array)
        .and_then(|tasks| tasks.iter().find(|t| t.get("id") == Some(&json!(id))));
    assert!(task.is_some(), "{next}");
    let task = task.unwrap();
    let file = task.get("promptFile").and_then(Value::as_str).unwrap();
    (std::fs::read_to_string(file).unwrap(), next.to_string())
}

#[test]
fn review_submit_host_error_names_the_host_s_error_in_the_task_s_failure() {
    // The retry says the host reported an error, never its words (realm @nick/craft, node #639).
    // No answer file was written.
    let (prompt, _) = prompt_after_host_error(&[]);
    assert!(
        prompt.contains(
            "Your previous answer was invalid: no answer came back; its host reported an error."
        ),
        "{prompt}"
    );
    assert!(!prompt.contains("upstream exploded"), "{prompt}");
    // The answers handed in leave the task out.
    let (prompt, _) = prompt_after_host_error(&["--answers", "NONE"]);
    assert!(
        prompt.contains(
            "Your previous answer was invalid: no answer was submitted; its host reported an error."
        ),
        "{prompt}"
    );
    assert!(!prompt.contains("upstream exploded"), "{prompt}");
}

/// A review asks its model before its first task by default (realm @nick/craft, node #923): a
/// model the host refuses stops it there, its answer and record naming the model and why.
#[test]
fn a_review_whose_model_the_host_refuses_stops_at_start_naming_it_in_its_record() {
    let mut review = Review::new();
    review.preflight = true;
    review.host(concat!(
        "#!/bin/sh\ncat > /dev/null\n",
        "echo \"ERROR: The 'gpt-x' model is not supported when using Codex with a ChatGPT account.\" >&2\n",
        "exit 1\n"
    ));
    let (code, said, events) = review.run(None);
    assert_eq!(code, Some(1), "{said}");
    let line = "preflight: Codex's own model was refused before any task ran: ERROR: The 'gpt-x' model is not supported when using Codex with a ChatGPT account.";
    assert!(said.contains(line), "{said}");
    assert_eq!(review.calls(), 1, "the probe alone ran");
    assert_eq!(events.last().unwrap()["verdict"], "INCOMPLETE");
    let records: Vec<Value> = std::fs::read_dir(review.path("home/.craft/runs"))
        .unwrap()
        .filter_map(|e| {
            let p = e.unwrap().path();
            (p.extension().is_some_and(|x| x == "json"))
                .then(|| serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap())
        })
        .collect();
    assert!(
        records.iter().any(|r| r["notRun"]
            .as_array()
            .is_some_and(|n| n.iter().any(|l| l == line))),
        "{records:?}"
    );
}
