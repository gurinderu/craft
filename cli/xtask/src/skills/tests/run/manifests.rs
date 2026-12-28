//! Manifest agreement through the command over complete old and renamed checkouts (realm @nick/craft, #1097).

use std::fs;
use std::path::Path;

use serde_json::{Value, json};

use super::super::super::{MANIFEST, run};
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

fn change_name(root: &Path, rel: &str, name: &str) {
    let mut doc = document(root, rel);
    let slot = if rel == CODEX {
        &mut doc["name"]
    } else {
        &mut doc["plugins"][0]["name"]
    };
    *slot = name.into();
    put(root, rel, &doc.to_string());
}

fn disagreements(rel: &str) {
    let mut got = Vec::new();
    let mut want = Vec::new();
    for (root, shipped, stale) in [
        (copy_of(&SHIPPED), "craft", "craft-review"),
        (switched(), "craft-review", "craft"),
    ] {
        let p = root.path();
        for wrong in [stale, "crafted"] {
            change_name(p, rel, wrong);
            let r = check(run, p, &[]);
            got.push((r.code, r.err));
            want.push((
                FAILED,
                format!(
                    "FAIL  {rel} :: does not name the plugin `{shipped}`, which {MANIFEST} ships\n"
                ),
            ));
        }
    }
    assert_eq!(got, want, "{rel}");
}

#[test]
fn codex_name_must_match() {
    disagreements(CODEX);
}

#[test]
fn claude_marketplace_must_include_the_shipped_name() {
    disagreements(MARKETS[0]);
}

#[test]
fn codex_marketplace_must_include_the_shipped_name() {
    disagreements(MARKETS[1]);
}

#[test]
fn consistent_old_and_new_trees_allow_unrelated_marketplace_names_and_entries() {
    for root in [copy_of(&SHIPPED), switched()] {
        for rel in MARKETS {
            let mut doc = document(root.path(), rel);
            doc["name"] = "unrelated-marketplace".into();
            let entries = doc["plugins"].as_array_mut().unwrap();
            entries.insert(0, json!({"name": "unrelated-plugin"}));
            entries.push(json!({"name": "craft-developer"}));
            put(root.path(), rel, &doc.to_string());
        }
        let r = check(run, root.path(), &[]);
        assert_eq!((r.code, r.err.as_str()), (PASSED, ""));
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
