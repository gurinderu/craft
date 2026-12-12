//! A triage saved before its arguments recorded the memory pin reads the repository's pin when it
//! is loaded, so a resumed recall names it; one that recorded none keeps none (realm @nick/craft,
//! node #923).

use super::*;
use crate::run::{Args, Phase};

fn saved(cwd: &Path, args: Args) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let state = TriageState {
        version: STATE_VERSION,
        cwd: cwd.to_path_buf(),
        args,
        phase: Phase::Gather,
        tasks: Vec::new(),
        seen: Seen::default(),
        degraded: Vec::new(),
        notes: Vec::new(),
        stopped: None,
        recovered_stop: None,
    };
    save(dir.path(), &state).unwrap();
    dir
}

fn pinned_repo() -> tempfile::TempDir {
    let repo = tempfile::tempdir().unwrap();
    std::fs::write(
        repo.path().join("AGENTS.md"),
        "craft-memory: mcp iskron @nick/craft\n",
    )
    .unwrap();
    repo
}

#[test]
fn a_state_saved_before_the_pin_was_recorded_reads_the_repositorys_pin() {
    let repo = pinned_repo();
    let dir = saved(repo.path(), Args::default());
    let args = load(dir.path()).unwrap().args;
    assert!(args.memory_pin_read);
    let pin = args.memory_pin.expect("read when loaded");
    assert_eq!(pin.value, "mcp iskron @nick/craft");
}

#[test]
fn a_state_that_recorded_no_pin_keeps_none() {
    let repo = pinned_repo();
    let args = Args {
        memory_pin_read: true,
        ..Args::default()
    };
    let dir = saved(repo.path(), args);
    let args = load(dir.path()).unwrap().args;
    assert_eq!(args.memory_pin, None);
}
