use std::collections::BTreeMap;

use craft_step::Model;
use serde_json::json;

use super::{files_of, size_of};
use crate::state::{RunState, STATE_VERSION, Task, TaskKind};

/// A run whose rust part is three files, cut into two directory slices.
fn run() -> RunState {
    serde_json::from_value(json!({
        "version": STATE_VERSION,
        "context": {"repo": "/r", "base": "origin/main", "spec": "", "craftRoot": null, "craftVersion": null},
        "diff": {"base": "origin/main", "mergeBase": "abc", "head": "def", "dirty": false,
                 "files": ["a.rs", "b.rs", "c.rs"], "stat": "", "log": ""},
        "tracks": [{"profile": "rust", "files": ["a.rs", "b.rs", "c.rs"]}],
        "uncovered": [], "light": false, "phase": "lenses", "tasks": [],
        "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
        "findings": [], "settled": [], "notes": [], "notRun": [],
        "units": {"directory": {"rust": [
            {"key": "s0", "files": ["a.rs"]},
            {"key": "s1", "files": ["b.rs", "c.rs"]}
        ]}}
    }))
    .unwrap()
}

fn lens(slice: Option<&str>) -> Task {
    let kind = TaskKind::Lens {
        profile: "rust".into(),
        lens: "errors".into(),
        round: 1,
        slice: slice.map(str::to_owned),
        with: Vec::new(),
    };
    Task::new(
        "t".into(),
        "t".into(),
        "p".into(),
        Model::Opus,
        json!({}),
        kind,
    )
}

#[test]
fn a_lens_is_given_its_own_slices_files_else_its_profiles_whole_part() {
    let run = run();
    assert_eq!(
        files_of(&run, &lens(Some("s1"))),
        Some(vec!["b.rs".into(), "c.rs".into()])
    );
    assert_eq!(files_of(&run, &lens(Some("s0"))), Some(vec!["a.rs".into()]));
    assert_eq!(
        files_of(&run, &lens(None)),
        Some(vec!["a.rs".into(), "b.rs".into(), "c.rs".into()])
    );
    let scout = Task::new(
        "s".into(),
        "s".into(),
        "p".into(),
        Model::Opus,
        json!({}),
        TaskKind::Scout {
            profile: "rust".into(),
        },
    );
    assert_eq!(
        files_of(&run, &scout),
        None,
        "a task of another kind is given no slice"
    );
}

#[test]
fn a_size_sums_the_lines_git_counted_and_is_unknown_when_it_could_not() {
    let files = vec!["b.rs".to_owned(), "c.rs".to_owned(), "gone.rs".to_owned()];
    let counted: BTreeMap<String, u64> = [("b.rs".to_owned(), 3), ("c.rs".to_owned(), 4)].into();
    let size = size_of(&files, Some(&counted));
    assert_eq!((size.files, size.lines), (3, Some(7)));
    assert_eq!(size_of(&files, None).lines, None);
}
