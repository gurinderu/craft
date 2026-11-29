use std::collections::BTreeSet;
use std::fs;

use serde_json::json;

use super::super::refs::{FOREIGN, Refs, foreign_dependencies, unresolved};
use super::super::scan::md_files;
use crate::scratch::{dir, put};

fn refs() -> Refs {
    Refs::new().unwrap()
}

fn set(ids: &[&str]) -> BTreeSet<String> {
    ids.iter().map(|s| (*s).to_owned()).collect()
}

#[test]
fn every_craft_slug_once() {
    assert_eq!(
        refs().craft("see craft:rust-reviewer and craft:rust-miri and craft:rust-reviewer again"),
        set(&["rust-miri", "rust-reviewer"])
    );
}

#[test]
fn unresolved_refs_are_those_absent_from_the_known_sorted() {
    let known = set(&["rust-review", "rust-reviewer"]);
    assert_eq!(
        unresolved(&set(&["rust-reviewer", "ghost"]), &known),
        ["ghost"]
    );
    assert!(unresolved(&set(&["rust-review"]), &known).is_empty());
    assert_eq!(
        unresolved(&set(&["zeta", "alpha"]), &set(&[])),
        ["alpha", "zeta"]
    );
}

#[test]
fn a_foreign_ref_is_found_once_sorted_and_craft_refs_and_rust_paths_are_not() {
    let text = "see superpowers:verification-before-completion and superpowers:receiving-code-review and superpowers:verification-before-completion";
    assert_eq!(
        refs().foreign(text, &FOREIGN),
        [
            "superpowers:receiving-code-review",
            "superpowers:verification-before-completion"
        ]
    );
    assert!(
        refs()
            .foreign(
                "craft:rust-review uses Result::Ok and https://x.dev",
                &FOREIGN
            )
            .is_empty()
    );
    // An ASCII word boundary, as JavaScript's `\b`: a letter outside ASCII before it is no word character.
    assert_eq!(
        refs().foreign("ésuperpowers:x", &FOREIGN),
        ["superpowers:x"]
    );
    assert!(refs().foreign("xsuperpowers:x", &FOREIGN).is_empty());
}

#[test]
fn markdown_files_are_walked_into_subdirectories_so_a_nested_foreign_ref_is_caught() {
    let d = dir();
    put(d.path(), "SKILL.md", "# ok, no foreign refs\n");
    put(
        d.path(),
        "reference/deep.md",
        "see superpowers:executing-plans\n",
    );
    put(d.path(), "reference/notes.txt", "superpowers:x\n");
    let files = md_files(d.path()).unwrap();
    assert_eq!(files, ["SKILL.md", "reference/deep.md"]);
    let hits: Vec<String> = files
        .iter()
        .flat_map(|f| refs().foreign(&fs::read_to_string(d.path().join(f)).unwrap(), &FOREIGN))
        .collect();
    assert_eq!(hits, ["superpowers:executing-plans"]);
}

#[test]
fn markdown_files_are_walked_breadth_first_by_name() {
    let d = dir();
    for f in ["b.md", "a/z.md", "a/b/c.md", "c.md"] {
        put(d.path(), f, "");
    }
    assert_eq!(
        md_files(d.path()).unwrap(),
        ["b.md", "c.md", "a/z.md", "a/b/c.md"]
    );
}

#[test]
fn relative_md_links_skip_urls_anchors_absolute_paths_and_other_targets() {
    let text = "see [a](techniques.md) and [b](sub/core.md#part) and [c](https://x.dev/y.md) and [d](../rust.md) and [e](api-design)";
    assert_eq!(
        refs().md_links(text),
        ["../rust.md", "sub/core.md", "techniques.md"]
    );
    let text =
        "[a](x.md #frag) [b](/abs.md) [c](#only) [d](dir/a:b.md) [e](mailto:x.md) [f](HTTP:y.md)";
    assert_eq!(refs().md_links(text), ["dir/a:b.md", "x.md"]);
}

#[test]
fn a_foreign_dependency_in_the_plugin_or_a_marketplace_entry_is_flagged_sorted() {
    let deps = |m| foreign_dependencies(&m, &FOREIGN);
    assert_eq!(
        deps(json!({ "dependencies": ["superpowers@claude-plugins-official"] })),
        ["superpowers@claude-plugins-official"]
    );
    assert_eq!(
        deps(json!({ "plugins": [{ "dependencies": ["superpowers"] }] })),
        ["superpowers"]
    );
    assert!(deps(json!({ "dependencies": ["some-other-plugin@x"] })).is_empty());
    assert!(deps(json!({})).is_empty());
    assert_eq!(
        deps(json!({ "dependencies": ["superpowers@z", "superpowers@a"], "plugins": [{}] })),
        ["superpowers@a", "superpowers@z"]
    );
    assert_eq!(
        deps(json!({ "dependencies": [["superpowers"], 5, null] })),
        ["superpowers"]
    );
    // A bare string is one dependency, in a marketplace entry and at the top alike.
    assert_eq!(
        deps(json!({ "plugins": [{ "dependencies": "superpowers@x" }] })),
        ["superpowers@x"]
    );
    assert_eq!(
        deps(json!({ "dependencies": "superpowers" })),
        ["superpowers"]
    );
    assert!(deps(json!({ "dependencies": "", "plugins": [{ "dependencies": null }, { "dependencies": false }] })).is_empty());
}
