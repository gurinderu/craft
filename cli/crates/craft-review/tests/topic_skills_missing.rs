//! A plugin that lacks a topic rubric file a lens loads: the lens's prompt and the report say so, never
//! passing the name over as prose (realm @nick/craft, node #931).

#![expect(
    clippy::unwrap_used,
    reason = "the helpers are steps of the tests, failing loudly like them"
)]

mod common;

use std::path::{Path, PathBuf};

use common::topic::{delivery, picked, prompt};
use common::{answers, fixture, ids, lens, verdict};
use craft_review::step;
use serde_json::{Value, json};

/// A plugin root that holds every skill of the checkout's delivery but the file `without`.
fn root_without(dir: &Path, without: &str) -> PathBuf {
    let root = dir.join("plugin");
    let skills = root.join("skills");
    std::fs::create_dir_all(&skills).unwrap();
    for entry in std::fs::read_dir(delivery().join("skills")).unwrap() {
        let entry = entry.unwrap();
        let to = skills.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir(&entry.path(), &to);
        } else {
            // A file beside the skills (their delivery marks) is copied as it is.
            std::fs::copy(entry.path(), to).unwrap();
        }
    }
    std::fs::remove_file(skills.join(without)).unwrap();
    root
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if path.is_dir() {
            copy_dir(&path, &to.join(entry.file_name()));
        } else {
            std::fs::copy(&path, to.join(entry.file_name())).unwrap();
        }
    }
}

/// Every pending task of `s` answered: each lens with a rubric it read, the dedup with no group,
/// each verifier upholding.
fn answered(s: &Value) -> serde_json::Map<String, Value> {
    let all: serde_json::Map<String, Value> = ids(s)
        .into_iter()
        .map(|id| {
            let a = if id.starts_with("dedup") {
                json!({"groups": []})
            } else if id.starts_with("verify") {
                verdict(false)
            } else {
                lens("x", &[])
            };
            (id, a)
        })
        .collect();
    answers(Value::Object(all))
}

#[test]
fn a_plugin_without_the_topic_rubric_says_so_in_the_prompt_and_the_report() {
    let repo = fixture(true);
    let out = tempfile::tempdir().unwrap();
    let root = root_without(out.path(), "rust-review/unsafe.md");
    let (run, mut s) = picked(repo.path(), out.path(), &root, &["safety", "concurrency"]);
    let p = prompt(&s, "safety");
    assert!(
        p.contains("- `rust-review/unsafe.md`: no absolute path is known to this run"),
        "a rubric craft names and the plugin lacks is said, never passed over: {p}"
    );
    assert!(p.contains("=== INLINED RUBRIC: rust-review ==="), "{p}");
    for _ in 0..8 {
        if s["done"] == json!(true) {
            break;
        }
        s = step::submit(&run, Some(&answered(&s))).unwrap();
    }
    assert_eq!(s["done"], json!(true), "{s}");
    let degraded = s["degraded"].to_string();
    assert!(
        degraded.contains("could not be named by an absolute path")
            && degraded.contains("rust-review/unsafe.md"),
        "{degraded}"
    );
}
