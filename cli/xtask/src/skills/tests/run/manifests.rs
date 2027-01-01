//! Manifest agreement through the command over complete old and renamed checkouts (realm @nick/craft, #1097).

use std::fs;
use std::path::Path;

use serde_json::{Value, json};

use super::super::super::{MANIFEST, run};
use super::super::manifests::split;
use super::prefixes::switched;
use super::{SHIPPED, copy_of};
use crate::cli::{FAILED, PASSED};
use crate::scratch::{put, run as check};

const CODEX: &str = ".codex-plugin/plugin.json";
const MARKETS: [&str; 2] = [
    ".claude-plugin/marketplace.json",
    ".agents/plugins/marketplace.json",
];

fn document(root: &Path, rel: &str) -> Value {
    serde_json::from_str(&fs::read_to_string(root.join(rel)).unwrap()).unwrap()
}

fn with_unrelated(mut doc: Value, name: &str, first: bool) -> Value {
    let source = json!({"source": "url", "url": "https://example.invalid/unrelated.git"});
    let entries = doc["plugins"].as_array_mut().unwrap();
    let position = if first { 0 } else { entries.len() };
    entries.insert(position, json!({"name": name, "source": source}));
    doc
}

#[test]
fn each_manifest_is_judged_by_the_name_and_version_of_the_claude_code_one() {
    for (root, shipped, stale) in [
        (copy_of(&SHIPPED), "craft", "craft-review"),
        (switched(), "craft-review", "craft"),
    ] {
        let p = root.path();
        let codex = document(p, CODEX);
        for wrong in [stale, "crafted"] {
            let mut doc = codex.clone();
            doc["name"] = wrong.into();
            put(p, CODEX, &doc.to_string());
            let r = check(run, p, &[]);
            let want = format!(
                "FAIL  {CODEX} :: does not name the plugin `{shipped}`, which {MANIFEST} ships\n"
            );
            assert_eq!((r.code, r.err), (FAILED, want));
        }
        put(p, CODEX, &codex.to_string());
    }
    let root = switched();
    let p = root.path();
    for rel in MARKETS {
        put(p, rel, &split(rel, "0.0.1", true).to_string());
    }
    let r = check(run, p, &[]);
    assert_eq!(r.code, FAILED);
    let lines: Vec<&str> = r.err.lines().collect();
    assert_eq!(lines.len(), 2, "{lines:#?}");
    for (line, plugin) in lines.iter().zip(["craft-review", "craft-developer"]) {
        let start = format!("FAIL  {} :: entry `{plugin}` takes", MARKETS[1]);
        assert!(
            line.starts_with(&start) && line.contains("codex-v0.0.1"),
            "{line}"
        );
    }
}

#[test]
fn consistent_old_and_new_trees_allow_unrelated_marketplace_names_and_entries() {
    for root in [copy_of(&SHIPPED), switched()] {
        let originals = MARKETS.map(|rel| document(root.path(), rel));
        for first in [false, true] {
            for (rel, original) in MARKETS.into_iter().zip(&originals) {
                let mut doc = with_unrelated(original.clone(), "unrelated-plugin", first);
                doc["name"] = "unrelated-marketplace".into();
                put(root.path(), rel, &doc.to_string());
            }
            let r = check(run, root.path(), &[]);
            assert_eq!((r.code, r.err.as_str()), (PASSED, ""));
        }
    }
}

#[test]
fn missing_unreadable_or_malformed_manifest_fails_at_its_path() {
    let root = copy_of(&SHIPPED);
    let p = root.path();
    for rel in [CODEX].into_iter().chain(MARKETS) {
        fs::remove_file(p.join(rel)).unwrap();
    }
    for directory in [false, true] {
        for rel in [CODEX].into_iter().chain(MARKETS) {
            if directory {
                fs::create_dir(p.join(rel)).unwrap();
            }
        }
        let r = check(run, p, &[]);
        assert_eq!(r.code, FAILED, "{}", r.out);
        for rel in [CODEX].into_iter().chain(MARKETS) {
            assert!(
                r.err.contains(&format!("FAIL  {rel} :: cannot be read: ")),
                "{}",
                r.err
            );
        }
    }
    for rel in [CODEX].into_iter().chain(MARKETS) {
        fs::remove_dir(p.join(rel)).unwrap();
        put(p, rel, "{");
    }
    let r = check(run, p, &[]);
    assert_eq!(r.code, FAILED);
    for rel in [CODEX].into_iter().chain(MARKETS) {
        assert!(
            r.err.contains(&format!("FAIL  {rel} :: not JSON: ")),
            "{}",
            r.err
        );
    }
}
