//! The slot reads each record's history in the repository its scope check ran in, so the merge
//! the scope check looked up is not looked up again (realm @nick/craft, node #874).

use std::cell::RefCell;

use craft_store::git::Probe;

use crate::memory::Memory;
use crate::memory::history::tests::{linked, merged_repo};
use crate::memory::history::{History, of_all_by};

#[test]
fn the_slot_hands_its_scope_checks_repository_to_the_history() {
    let (t, merge) = merged_repo();
    let m = Memory {
        decisions: vec![linked("owner/repo", 5)],
        ..Memory::default()
    };
    let asked: RefCell<Vec<String>> = RefCell::new(Vec::new());
    let git = |args: &[&str]| {
        asked.borrow_mut().push(args.join(" "));
        match args {
            ["rev-parse", "--is-shallow-repository"] => Probe::Said("false".into()),
            ["log", "-1", "--format=%cs", c] if *c == merge => Probe::Said("2026-05-02".into()),
            ["tag", "--contains", c, ..] if *c == merge => Probe::Said(String::new()),
            _ => Probe::Failed,
        }
    };
    let slot = m.slot_with(t.path(), &["src/a.rs".into()], &|repo, ds, scope| {
        of_all_by(repo, ds, scope, &git)
    });
    let h: &History = &slot.records[0].history;
    assert!(
        h.known && h.line.contains("PR #5 merged 2026-05-02"),
        "{h:?}"
    );
    let asked = asked.borrow();
    assert!(
        !asked.iter().any(|a| a.contains("--first-parent")),
        "the merge was looked up again: {asked:?}"
    );
}
