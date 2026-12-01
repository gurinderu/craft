//! What a map cannot say is refused, not guessed — each case over one fixture, read by the command (`read`, the
//! library's `locate`) and by the gate's JavaScript reader (integrations/shared/engine-locate.mjs) alike.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::js_locate;
use crate::{locate, read};

const LINE: &str = "const first = 1; const second = 2;";

/// A plugin root in a scratch directory of its own, so a source can stand outside it: `workflows/span.js.map` over
/// `sources`, no bundle beside it, and `source.js` at the root.
struct Fixture {
    dir: tempfile::TempDir,
    root: PathBuf,
}

fn fixture(sources: &[&str], mappings: &str) -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("plugin");
    std::fs::create_dir_all(root.join("workflows")).unwrap();
    let map = json!({"version": 3, "sources": sources, "names": [], "mappings": mappings});
    std::fs::write(root.join("workflows/span.js.map"), map.to_string()).unwrap();
    std::fs::write(root.join("source.js"), format!("{LINE}\n")).unwrap();
    Fixture { dir, root }
}

/// What both readers give at each position of line 1: `[file, line, column, text]`, or `[why]`.
fn both(root: &Path, columns: &[usize]) -> Vec<Value> {
    let ours: Vec<Value> = columns
        .iter()
        .map(|&c| match locate(root, "span", 1, c) {
            Ok(p) => json!([p.file, p.line, p.column, p.text]),
            Err(why) => json!([why.to_string()]),
        })
        .collect();
    let asked: Vec<Value> = columns.iter().map(|&c| json!(["span", 1, c])).collect();
    assert_eq!(js_locate(root, &asked), ours, "the two readers agree");
    ours
}

fn unmapped(column: usize) -> Value {
    json!([format!(
        "workflows/span.js:1:{column} maps to no source — the banner (meta, the version stamp) and the closing call of __run are not mapped"
    )])
}

#[test]
fn a_generated_only_segment_ends_the_mapping_before_it_until_the_next_mapped_one() {
    // Column 1 is source.js 1:1; column 2 starts a span with no source; column 4 is source.js 1:3.
    let fx = fixture(&["../source.js"], "AAAA,C,EAAE");
    assert_eq!(
        both(&fx.root, &[1, 2, 3, 4, 9]),
        [
            json!(["source.js", 1, 1, LINE]),
            unmapped(2),
            unmapped(3),
            json!(["source.js", 1, 3, LINE]),
            json!(["source.js", 1, 3, LINE]),
        ]
    );
    assert_eq!(
        read(&fx.root, "span", "1:1").unwrap(),
        ["source.js:1:1", &format!("  {LINE}")]
    );
    assert_eq!(
        read(&fx.root, "span", "1:2").unwrap_err().to_string(),
        unmapped(2)[0]
    );
}

#[test]
fn a_segment_of_any_arity_but_one_four_or_five_is_refused() {
    for (bad, fields) in [("AA", 2), ("AAA", 3), ("AAAAAA", 6)] {
        let fx = fixture(&["../source.js"], &format!("AAAA,{bad}"));
        let why =
            format!("source map segment '{bad}' has {fields} fields — a segment has 1, 4 or 5");
        assert_eq!(both(&fx.root, &[1]), [json!([why])], "{bad}");
        assert_eq!(read(&fx.root, "span", "1:1").unwrap_err().to_string(), why);
    }
    let named = fixture(&["../source.js"], "AAAAA");
    assert_eq!(
        both(&named.root, &[1]),
        [json!(["source.js", 1, 1, LINE])],
        "a fifth field, the name, is read past"
    );
}

#[test]
fn a_source_resolving_outside_the_root_keeps_its_place_but_gives_none_of_its_text() {
    let sources = [
        "../../outside.js",
        "../source.js",
        "../../plugin-x/y.js",
        "../inner",
        "../..inside.js",
    ];
    let fx = fixture(&sources, "AAAA,CCAA,CCAA,CCAA,CCAA");
    std::fs::write(fx.root.join("..inside.js"), format!("{LINE}\n")).unwrap();
    std::fs::write(fx.dir.path().join("outside.js"), "secret\n").unwrap();
    // A sibling whose name has the root's as a prefix is outside it; a directory inside it has no text; a file inside
    // it whose name starts with two dots is inside it.
    std::fs::create_dir(fx.dir.path().join("plugin-x")).unwrap();
    std::fs::write(fx.dir.path().join("plugin-x/y.js"), "secret\n").unwrap();
    std::fs::create_dir(fx.root.join("inner")).unwrap();
    assert_eq!(
        both(&fx.root, &[1, 2, 3, 4, 5]),
        [
            json!(["../outside.js", 1, 1, null]),
            json!(["source.js", 1, 1, LINE]),
            json!(["../plugin-x/y.js", 1, 1, null]),
            json!(["inner", 1, 1, null]),
            json!(["..inside.js", 1, 1, LINE]),
        ]
    );
    assert_eq!(
        read(&fx.root, "span", "1:1").unwrap(),
        ["../outside.js:1:1"]
    );
}

#[cfg(unix)]
#[test]
fn a_source_linked_out_of_the_root_gives_no_text_and_one_linked_within_it_does() {
    use std::os::unix::fs::symlink;
    let fx = fixture(&["../out.js", "../in.js", "../dir/x.js"], "AAAA,CCAA,CCAA");
    std::fs::write(fx.dir.path().join("outside.js"), "secret\n").unwrap();
    std::fs::create_dir(fx.dir.path().join("dir")).unwrap();
    std::fs::write(fx.dir.path().join("dir/x.js"), "secret\n").unwrap();
    symlink(fx.dir.path().join("outside.js"), fx.root.join("out.js")).unwrap();
    symlink(fx.root.join("source.js"), fx.root.join("in.js")).unwrap();
    symlink(fx.dir.path().join("dir"), fx.root.join("dir")).unwrap();
    assert_eq!(
        both(&fx.root, &[1, 2, 3]),
        [
            json!(["out.js", 1, 1, null]),
            json!(["in.js", 1, 1, LINE]),
            json!(["dir/x.js", 1, 1, null]),
        ]
    );
    let linked_root = fx.dir.path().join("linked-plugin");
    symlink(&fx.root, &linked_root).unwrap();
    assert_eq!(
        both(&linked_root, &[2]),
        [json!(["in.js", 1, 1, LINE])],
        "a root reached through a link reads its own sources"
    );
}

#[test]
fn a_harness_position_needs_the_bundle_beside_the_map_and_a_bare_one_does_not() {
    let fx = fixture(&["../source.js"], "AAAA");
    assert_eq!(
        read(&fx.root, "span", "workflow.js:1:1")
            .unwrap_err()
            .to_string(),
        "workflows/span.js is absent beside its map — a workflow.js:<line> counts that file's lines with meta cut out, so it cannot be read without it: give the file's own <line>:<column>"
    );
    assert_eq!(read(&fx.root, "span", "1:1").unwrap()[0], "source.js:1:1");
    assert!(
        read(&fx.root, "none", "workflow.js:1:1")
            .unwrap_err()
            .to_string()
            .starts_with("workflows/none.js.map is absent"),
        "no map and no bundle: no such engine"
    );
}
