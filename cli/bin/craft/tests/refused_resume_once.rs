//! A review its driver stopped while the run store was down, then resumed over a checkout that
//! moved, through the real binary and a real store: the stop its first attempt failed to file is
//! filed once, by the resume that set it aside, and the refused resume — which changed nothing in
//! the run — files no INCOMPLETE record of its own, whether the driver then files the refusal
//! (`craft review unfinished`) or recovers the lost resume (`craft review recover`): one record
//! for one stop (realm @nick/craft, nodes #875, #883).
#![cfg(unix)]
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "the fixture fails the test loudly, like the tests it serves"
)]

mod store_fixture;

use std::path::Path;
use std::process::{Command, Output};

use serde_json::Value;
use store_fixture::{records, started, submit};

/// `home`'s run store blocked — a regular file where its directory is, every write failing — or
/// restored.
fn store_blocked(home: &Path, blocked: bool) {
    let (runs, held) = (home.join(".craft/runs"), home.join(".craft/runs.held"));
    if blocked {
        std::fs::create_dir_all(home.join(".craft")).unwrap();
        if runs.exists() {
            std::fs::rename(&runs, &held).unwrap();
        }
        std::fs::write(&runs, "not a directory").unwrap();
    } else {
        std::fs::remove_file(&runs).unwrap();
        if held.exists() {
            std::fs::rename(&held, &runs).unwrap();
        }
    }
}

/// `craft review <args…> --run <run>` under `home`.
fn review(run: &Path, home: &Path, path: &str, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_craft"))
        .arg("review")
        .args(args)
        .arg("--run")
        .arg(run)
        .env("PATH", path)
        .env("HOME", home)
        .env_remove("CRAFT_ROOT")
        .env_remove("CLAUDE_PLUGIN_ROOT")
        .env_remove("CLAUDE_CONFIG_DIR")
        .output()
        .unwrap()
}

fn json(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|_| {
        panic!(
            "{}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

/// The INCOMPLETE records the store under `home` holds.
fn incomplete(home: &Path) -> usize {
    records(home)
        .iter()
        .filter_map(|r| serde_json::from_str::<Value>(r).ok())
        .filter(|r| r["verdict"] == "INCOMPLETE")
        .count()
}

/// A run started, stopped by its driver while the store was down (its record failed), then its
/// checkout moved and its resume refused: its directory, HOME and PATH.
fn refused_after_a_lost_stop(tmp: &Path) -> (std::path::PathBuf, std::path::PathBuf, String) {
    refused_after(tmp, false)
}

/// [`refused_after_a_lost_stop`], the store still down while the resume sets the stop aside when
/// `down`, so the resume cannot file it either.
fn refused_after(tmp: &Path, down: bool) -> (std::path::PathBuf, std::path::PathBuf, String) {
    let (run, home, path, out) = started(tmp);
    assert!(out.status.success(), "{out:?}");
    store_blocked(&home, true);
    let stopped = json(&review(
        &run,
        &home,
        &path,
        &["unfinished", "--cause", "host"],
    ));
    assert_eq!(stopped["filed"], false, "{stopped}");
    store_blocked(&home, false);
    assert_eq!(incomplete(&home), 0);
    let code = tmp.join("repo");
    std::fs::write(code.join("lib.rs"), "pub fn f() -> u8 { 2 }\n").unwrap();
    let moved = Command::new("git")
        .arg("-C")
        .arg(&code)
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(["-c", "commit.gpgsign=false", "commit", "-qam", "fix: f"])
        .status()
        .unwrap();
    assert!(moved.success());
    if down {
        store_blocked(&home, true);
    }
    let resumed = submit(&run, &home, &path, &["--resume"]);
    if down {
        store_blocked(&home, false);
    }
    let err = String::from_utf8_lossy(&resumed.stderr);
    assert!(!resumed.status.success(), "the resume is refused: {err}");
    assert!(err.contains("HEAD moved since this run stopped"), "{err}");
    (run, home, path)
}

#[test]
fn a_refused_resume_after_a_lost_stop_files_one_record_when_the_driver_files_the_refusal() {
    let tmp = tempfile::tempdir().unwrap();
    let (run, home, path) = refused_after_a_lost_stop(tmp.path());
    assert_eq!(
        incomplete(&home),
        1,
        "the resume filed the stop it set aside"
    );
    let refused = json(&review(
        &run,
        &home,
        &path,
        &["unfinished", "--cause", "start"],
    ));
    assert_eq!(refused["filed"], false, "{refused}");
    assert!(
        refused["why"]
            .as_str()
            .unwrap()
            .contains("set this stop's stopped part aside"),
        "{refused}"
    );
    assert_eq!(incomplete(&home), 1, "one record for one stop");
}

#[test]
fn a_refused_resume_after_a_lost_stop_files_one_record_when_the_driver_recovers_it() {
    let tmp = tempfile::tempdir().unwrap();
    let (run, home, path) = refused_after_a_lost_stop(tmp.path());
    let recovered = json(&review(&run, &home, &path, &["recover"]));
    assert_eq!(recovered["ending"], "stopped", "{recovered}");
    assert_eq!(recovered["filed"]["filed"], false, "{recovered}");
    assert_eq!(incomplete(&home), 1, "one record for one stop");
}

/// The resume could not file the stop it set aside either: the driver's filing of the refusal
/// files that stop now, its one record, and nothing of the refusal's own.
#[test]
fn a_refused_resume_that_could_not_file_the_stop_leaves_it_to_the_driver_s_filing() {
    let tmp = tempfile::tempdir().unwrap();
    let (run, home, path) = refused_after(tmp.path(), true);
    assert_eq!(incomplete(&home), 0);
    let refused = json(&review(
        &run,
        &home,
        &path,
        &["unfinished", "--cause", "start"],
    ));
    assert_eq!(refused["filed"], true, "{refused}");
    assert_eq!(incomplete(&home), 1, "one record for one stop");
    let again = json(&review(
        &run,
        &home,
        &path,
        &["unfinished", "--cause", "start"],
    ));
    assert_eq!(again["filed"], false, "{again}");
    assert_eq!(incomplete(&home), 1, "never twice");
}
