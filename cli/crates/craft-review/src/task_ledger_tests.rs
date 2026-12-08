use std::collections::BTreeMap;

use craft_step::Model;
use serde_json::json;

use super::{files_of, size_of, tiers};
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

/// A lens's finding counts by the one it settled as: moved to its symbol's line, or folded by a
/// dedup into another — by a later dedup again — (realm @nick/craft, node #892).
#[test]
fn a_finding_is_tiered_by_every_key_it_was_raised_under() {
    let mut r = run();
    let f = |line: u32, title: &str| json!({"file": "a.rs", "line": line, "title": title});
    let mut moved = f(3, "moved");
    moved["lineFrom"] = json!(40);
    moved["tier"] = json!("confirmed");
    let mut kept = f(1, "kept");
    kept["tier"] = json!("refuted");
    r.settled = vec![moved, kept];
    r.folded_keys = BTreeMap::from([
        ("a.rs:1:kept copy".to_owned(), "a.rs:1:kept".to_owned()),
        ("a.rs:9:first".to_owned(), "a.rs:9:second".to_owned()),
        ("a.rs:9:second".to_owned(), "a.rs:40:moved".to_owned()),
        ("a.rs:7:lost".to_owned(), "a.rs:8:gone".to_owned()),
    ]);
    let t = tiers(&r);
    let at = |k: &str| t.get(k).map(String::as_str);
    assert_eq!(at("a.rs:3:moved"), Some("confirmed"));
    assert_eq!(
        at("a.rs:40:moved"),
        Some("confirmed"),
        "the line it was raised at"
    );
    assert_eq!(at("a.rs:1:kept"), Some("refuted"));
    assert_eq!(
        at("a.rs:1:kept copy"),
        Some("refuted"),
        "folded into another"
    );
    assert_eq!(at("a.rs:9:first"), Some("confirmed"), "folded twice");
    assert_eq!(at("a.rs:7:lost"), None, "folded into one never settled");
}
