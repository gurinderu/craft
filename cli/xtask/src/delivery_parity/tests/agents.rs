//! How a delivery's agents are read.

use std::fs;

use super::super::agents::read_agents;
use crate::scratch::{dir, put};

#[test]
fn agents_are_read_in_file_name_order_only_md_each_body_as_written() {
    let d = dir();
    for (f, body) in [
        ("zeta.md", "z"),
        ("alpha.md", "\u{FEFF}a"),
        ("a-b.md", "ab"),
        ("mid.md", "m"),
        ("notes.txt", "no"),
    ] {
        put(d.path(), f, body);
    }
    fs::write(d.path().join("bad.md"), b"x\xffy").unwrap();
    let agents = read_agents(d.path()).unwrap();
    let read: Vec<(&str, &str)> = agents.iter().collect();
    assert_eq!(
        read,
        [
            ("a-b", "ab"),
            ("alpha", "\u{FEFF}a"),
            ("bad", "x\u{FFFD}y"),
            ("mid", "m"),
            ("zeta", "z")
        ]
    );
}

#[test]
fn a_missing_directory_reads_empty_and_any_other_failure_names_its_path() {
    let d = dir();
    assert!(
        read_agents(&d.path().join("no-such-dir"))
            .unwrap()
            .is_empty()
    );
    put(d.path(), "not-a-directory", "plain file\n");
    let e = read_agents(&d.path().join("not-a-directory")).unwrap_err();
    assert!(
        e.contains("not-a-directory") && e.contains("Not a directory"),
        "{e}"
    );
}

#[test]
fn an_md_entry_that_cannot_be_read_names_the_file() {
    let d = dir();
    fs::create_dir(d.path().join("oops.md")).unwrap();
    let e = read_agents(d.path()).unwrap_err();
    assert!(e.contains("oops.md") && e.contains("Is a directory"), "{e}");
}
