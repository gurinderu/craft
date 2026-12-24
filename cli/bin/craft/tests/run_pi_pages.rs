//! `craft review run` on a pi whose provider answers with a proxy's page (realm @nick/craft, node
//! #1012): no word of the page reaches an event, the log, the run's state or a saved attempt.
#![cfg(unix)]
#![expect(
    clippy::unwrap_used,
    reason = "the fixture helpers fail the test loudly, like the tests they serve"
)]

mod common;

use std::path::Path;
use std::process::Command;

use serde_json::json;

const MARKER: &str = "private-marker";
const NEUTRAL: &str = "a proxy returned a page";

fn git(dir: &Path, args: &[&str]) {
    let ok = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(args)
        .output()
        .unwrap();
    assert!(ok.status.success(), "git {args:?}");
}

/// Everything under `dir`, as one text.
fn contents(dir: &Path) -> String {
    let mut all = String::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            all.push_str(&contents(&path));
        } else {
            all.push_str(&String::from_utf8_lossy(&std::fs::read(&path).unwrap()));
        }
    }
    all
}

/// What a review said, events and answer, and all it saved, every call of its pi printing `out`
/// and `err` and exiting `code`.
fn review(out: &str, err: &str, code: i32) -> (String, String) {
    let tmp = tempfile::tempdir().unwrap();
    let (repo, home, pi) = (
        tmp.path().join("repo"),
        tmp.path().join("home"),
        tmp.path().join("pi"),
    );
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-q", "-b", "main"]);
    std::fs::write(repo.join("lib.rs"), "pub fn f() -> u8 { 0 }\n").unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-qm", "init"]);
    git(&repo, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    std::fs::write(repo.join("lib.rs"), "pub fn f() -> u8 { 1 }\n").unwrap();
    git(&repo, &["commit", "-qam", "feat: f"]);
    std::fs::write(tmp.path().join("out"), out).unwrap();
    std::fs::write(tmp.path().join("err"), err).unwrap();
    let at = tmp.path().display();
    let script = format!("#!/bin/sh\ncat '{at}/out'; cat '{at}/err' >&2; exit {code}\n");
    common::write_executable(&pi, &script).unwrap();
    let ran = Command::new(env!("CARGO_BIN_EXE_craft"))
        .args(["review", "run", "--backend", "pi", "--no-recall"])
        .args(["--no-gate", "--depth", "light", "--base", "origin/main"])
        .args(["--events", "json", "--host-bin"])
        .arg(&pi)
        .arg("--cwd")
        .arg(&repo)
        .arg("--craft-root")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.."))
        .env("HOME", &home)
        .env("CRAFT_CODE_GRAPH", "")
        .env("CRAFT_PACE_BACKOFF_MS", "1")
        .env_remove("CLAUDE_PLUGIN_ROOT")
        .env_remove("CRAFT_ROOT")
        .output()
        .unwrap();
    let said = [ran.stderr, ran.stdout].concat();
    (
        String::from_utf8_lossy(&said).into_owned(),
        contents(&home.join(".craft/runs")),
    )
}

#[test]
fn a_page_reaches_no_event_log_state_or_saved_attempt() {
    let failed = |words: &str| {
        json!({"type":"message_end","message":{
            "role":"assistant", "stopReason":"error", "content":[], "errorMessage":words
        }})
        .to_string()
    };
    let page = format!("503 <html>\n{MARKER}\n</html>");
    let commented = format!("402 <!--\n  {MARKER}\n-->\n<!DOCTYPE html>\n<html>x</html>");
    let beside = format!("{page}\nupstream failure").replace('\n', "\r\n");
    for (out, err, code, kept) in [
        (failed(&page), "", 0, NEUTRAL),
        (failed(&commented), "", 0, NEUTRAL),
        (String::new(), commented.as_str(), 1, NEUTRAL),
        (failed(&beside), "", 0, "upstream failure"),
        (page.replace('\n', "\r\n"), "", 1, NEUTRAL),
        (String::new(), page.as_str(), 1, NEUTRAL),
    ] {
        let (said, saved) = review(&out, err, code);
        for text in [&said, &saved] {
            assert!(!text.contains(MARKER), "{out} | {err}: {text}");
            assert!(text.contains(kept), "{out} | {err}: {text}");
        }
        // The probe's note and the tasks' failures were both said.
        assert!(said.contains(r#""type":"degraded""#), "{said}");
        assert!(said.contains(r#""type":"task_failed""#), "{said}");
    }
}
