use std::path::Path;

use serde_json::{Value, json};

use super::*;

/// A review's state in `dir`.
pub(in crate::run) fn review_in(dir: &Path) {
    let state = json!({
        "version": craft_review::state::STATE_VERSION,
        "context": {"repo": "/r", "base": "origin/main", "spec": "", "craftRoot": null, "craftVersion": null},
        "diff": {"base": "origin/main", "mergeBase": "abc", "head": "def", "dirty": false,
                 "files": ["src/lib.rs"], "stat": "", "log": ""},
        "tracks": [], "uncovered": [], "light": false, "phase": "lenses", "tasks": [],
        "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
        "findings": [], "settled": [], "notes": [], "notRun": []
    });
    std::fs::write(dir.join("state.json"), state.to_string()).unwrap();
}

fn driven(host_bin: &str) -> Driven {
    Driven {
        backend: "codex".into(),
        flags: vec![
            ("--host-bin".into(), host_bin.into()),
            ("--concurrency".into(), "1".into()),
        ],
    }
}

/// The start step of a run in `run` whose tasks start in `repo`.
fn step(run: &Path, repo: &str) -> Value {
    json!({"run": run.display().to_string(), "repo": repo})
}

fn saved(run: &Path) -> Option<Driven> {
    craft_review::state::load(run).unwrap().driven
}

/// A start whose tasks start in craft's own worktree of the pull request tells its run the host
/// binary found there, as its tasks find it; on Windows, where a program is resolved before the
/// child's directory, it stays where craft resolved it.
#[test]
fn a_start_laid_elsewhere_tells_its_run_the_host_bin_found_there() {
    let run = tempfile::tempdir().unwrap();
    review_in(run.path());
    let given = Some(Path::new("bin/codex"));
    let started = driven("/r/bin/codex");
    let told = rehomed(&step(run.path(), "/w"), Some(&started), given).unwrap();
    if cfg!(windows) {
        assert_eq!(told, None);
        assert_eq!(saved(run.path()), None);
    } else {
        let want = driven("/w/bin/codex");
        assert_eq!(told.as_ref(), Some(&want));
        assert_eq!(saved(run.path()), Some(want));
    }
}

/// Nothing moves — and the run's state is left as the start wrote it — for tasks that start where
/// craft resolved the binary, a binary named bare or by an absolute path, none given, or a
/// delegated run, whose resume carries no flags.
#[test]
fn nothing_moves_where_the_binary_resolves_alike() {
    let run = tempfile::tempdir().unwrap();
    review_in(run.path());
    let at = |repo, given: Option<&str>, started: &Driven| {
        rehomed(&step(run.path(), repo), Some(started), given.map(Path::new)).unwrap()
    };
    let here = resolved(Path::new("bin/codex"), Path::new("/r"))
        .display()
        .to_string();
    assert_eq!(at("/r", Some("bin/codex"), &driven(&here)), None);
    assert_eq!(at("/w", Some("codex"), &driven("codex")), None);
    assert_eq!(at("/w", Some("/o/codex"), &driven("/o/codex")), None);
    assert_eq!(at("/w", None, &driven("/r/bin/codex")), None);
    let delegated = Driven {
        backend: "opencode".into(),
        flags: Vec::new(),
    };
    assert_eq!(at("/w", Some("bin/opencode"), &delegated), None);
    assert_eq!(saved(run.path()), None);
}

/// A step that names no run or no repository, or a start with no command, tells nothing; a run
/// whose state cannot be read or written is said, never passed over.
#[test]
fn a_state_that_cannot_be_told_is_said() {
    let run = tempfile::tempdir().unwrap();
    let given = Some(Path::new("bin/codex"));
    let started = driven("/r/bin/codex");
    let no_run = json!({"repo": "/w"});
    assert_eq!(rehomed(&no_run, Some(&started), given), Ok(None));
    let no_repo = json!({"run": run.path().display().to_string()});
    assert_eq!(rehomed(&no_repo, Some(&started), given), Ok(None));
    assert_eq!(rehomed(&step(run.path(), "/w"), None, given), Ok(None));
    if !cfg!(windows) {
        let unread = rehomed(&step(run.path(), "/w"), Some(&started), given);
        assert!(unread.is_err(), "{unread:?}");
        review_in(run.path());
        std::fs::create_dir(run.path().join("state.json.tmp")).unwrap();
        let unsaved = rehomed(&step(run.path(), "/w"), Some(&started), given);
        assert!(unsaved.is_err(), "{unsaved:?}");
    }
}
