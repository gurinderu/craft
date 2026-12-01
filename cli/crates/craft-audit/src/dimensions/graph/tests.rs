use super::{audited, beside, block, unread};
use crate::dimensions::{DimensionSetup, Dimensions};

#[test]
fn the_audited_files_are_every_file_the_scouts_parts_took_and_none_outside() {
    let s = crate::report::tests::state(&["src/a.rs", "web/b.py"]);
    let mut got: Vec<String> = audited(&s.scout).into_iter().collect();
    got.sort();
    assert_eq!(
        got,
        ["src/a.rs", "web/b.py"],
        "README.md is outside every profile"
    );
}

#[test]
fn a_graph_read_that_died_selects_the_same_dimensions_says_so_and_keeps_a_skip() {
    let s = crate::report::tests::state(&["web/b.py"]);
    let on = unread(&s.cwd, &s.scout, Some(&DimensionSetup::default()));
    assert!(!on.skipped);
    assert_eq!(
        on.graph_skipped,
        "the code graph's read stopped before it answered"
    );
    assert_eq!(on.selected.len(), 4);
    assert!(unread(&s.cwd, &s.scout, None).skipped);
}

#[test]
fn the_work_beside_the_read_runs_and_a_start_asked_none_reads_no_graph() {
    let s = crate::report::tests::state(&["web/b.py"]);
    let mut ran = false;
    let d = beside(&s.cwd, &s.scout, None, || ran = true);
    assert!(ran);
    assert!(d.skipped && d.graph_skipped.is_empty() && d.graph.is_empty());
    let nothing = crate::report::tests::state(&[]);
    let none = beside(
        &nothing.cwd,
        &nothing.scout,
        Some(&DimensionSetup::default()),
        || {},
    );
    assert!(
        none.selected.is_empty() && !none.skipped,
        "no file, no dimension"
    );
}

#[test]
fn a_rust_dimension_has_no_graph_block_and_its_facts_are_said_found_by_the_audit() {
    let mut d = Dimensions::default();
    assert_eq!(block(&d, "rust-security"), "");
    d.facts.insert("rust-miri".into(), "x".into());
    assert_eq!(
        super::fact_block(&d, "rust-miri"),
        "FOUND BY THE AUDIT (before any agent): x"
    );
    assert_eq!(super::fact_block(&d, "rust-semver"), "");
}
