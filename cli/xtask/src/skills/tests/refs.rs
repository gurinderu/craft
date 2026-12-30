use std::fs;

use serde_json::json;

use super::super::refs::{FOREIGN, Refs, foreign_dependencies};
use super::super::scan::md_files;
use crate::scratch::{dir, put};

fn refs() -> Refs {
    Refs::new().unwrap()
}

fn own(text: &str) -> Vec<String> {
    refs().own(text).iter().map(ToString::to_string).collect()
}

#[test]
fn every_reference_under_each_of_craft_s_prefixes_once_as_written() {
    assert_eq!(
        own(
            "see craft:rust-reviewer and `craft-review:rust-miri`, (craft-developer:nixos) and craft:rust-reviewer again"
        ),
        [
            "craft:rust-reviewer",
            "craft-developer:nixos",
            "craft-review:rust-miri"
        ]
    );
    assert_eq!(
        own("craft-review:a/craft-developer:b"),
        ["craft-developer:b", "craft-review:a"]
    );
    // A line-break escape in an engine's source is no part of the name.
    assert_eq!(own(r"'run\ncraft-review:review'"), ["craft-review:review"]);
}

#[test]
fn a_reference_inside_underscore_emphasis_is_read_without_its_underscores() {
    for text in [
        "see _craft:ghost_.",
        "see __craft:ghost__.",
        "_craft:ghost_",
        "**_craft:ghost_**",
        r"'run\n_craft:ghost_'",
    ] {
        assert_eq!(own(text), ["craft:ghost"], "{text}");
    }
}

#[test]
fn another_plugin_s_prefix_is_not_craft_s_own() {
    assert_eq!(
        own(
            "other:review my-craft:review craft-reviewer:x my_craft-review:x my__craft:x my-_craft:x Xcraft:x craft-:x craft-review: x"
        ),
        Vec::<String>::new()
    );
}

#[test]
fn a_prefix_with_no_literal_name_is_read_with_what_stands_there_and_a_log_prefix_or_a_path_is_none()
{
    let open = |text: &str| -> Vec<String> {
        let found = refs().open(text);
        found.iter().map(ToString::to_string).collect()
    };
    for (text, want) in [
        ("`craft:{engine} run={run}`", "craft:{engine}"),
        ("`craft-review:${k.engine}`", "craft-review:${k.engine}"),
        (
            "(or craft-developer:<name>), then",
            "craft-developer:<name>",
        ),
        ("craft:{id}-reviewer; next", "craft:{id}-reviewer"),
        ("craft:{a}/b", "craft:{a}"),
        ("craft:NAME, as a placeholder", "craft:NAME"),
        ("`craft:9x`", "craft:9x"),
        ("'craft:' + name", "craft:"),
        ("\"craft:\"", "craft:"),
        ("starts with craft:", "craft:"),
        (r"'run\n_craft:<x>_'", "craft:<x>_"),
    ] {
        assert_eq!(open(text), [want], "{text}");
    }
    assert_eq!(
        open("craft:<a>, craft:<a> and craft-review:<a>"),
        ["craft:<a>", "craft-review:<a>"]
    );
    for text in [
        "craft: a message",
        "craft:\na message",
        "craft::path",
        "craft:review",
        "my-craft:{x} my_craft:<x> Xcraft: crafted:{x} other:{x}",
    ] {
        assert_eq!(open(text), Vec::<String>::new(), "{text}");
    }
}

#[test]
fn a_plugin_before_craft_s_marketplace_is_read_once_and_no_other_name_or_marketplace_is() {
    let installed = |text: &str| -> Vec<String> {
        let found = refs().installed(text);
        found.iter().map(ToString::to_string).collect()
    };
    assert_eq!(
        installed(
            "/plugin install craft@craft craft-review@craft, `craft-developer@craft`\ncraft@craft"
        ),
        ["craft@craft", "craft-developer@craft", "craft-review@craft"]
    );
    for text in [
        "craft@craft",
        "Install craft@craft.",
        "_craft@craft_",
        r"'run\ncraft@craft\n'",
        "\"craft@craft\": true",
    ] {
        assert_eq!(installed(text), ["craft@craft"], "{text}");
    }
    for text in [
        "gurinderu/craft@v0.72.0 craft@v1 craft@<tag> craft@localhost @nick/craft",
        "my-craft@craft my_craft@craft Xcraft@craft crafted@craft other@craft",
        "craft@craft-foo craft@craft_foo craft@crafted craft@craft2 craft@craft.dev",
        "craft @craft craft@ craft craft:craft",
    ] {
        assert_eq!(installed(text), Vec::<String>::new(), "{text}");
    }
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
