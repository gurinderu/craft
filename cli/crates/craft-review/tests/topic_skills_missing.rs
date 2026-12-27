//! A plugin that lacks a topic rubric file a lens loads: the lens's prompt and the report say so, never
//! passing the name over as prose (realm @nick/craft, node #931). A run an earlier craft started,
//! whose prompts name a topic as a skill of its own, resumed under a plugin without that skill is
//! pointed at the topic's rubric file.

#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the helpers are steps of the tests, failing loudly like them"
)]

mod common;

use std::path::{Path, PathBuf};

use common::topic::{delivery, path_of, picked, prompt};
use common::{answers, fixture, ids, lens, verdict};
use craft_review::step::{self, Said};
use craft_review::{prompts, state};
use serde_json::{Value, json};

/// A plugin root that holds every skill of the checkout's delivery.
fn root(dir: &Path) -> PathBuf {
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
    root
}

/// [`root`] but for the file `without`.
fn root_without(dir: &Path, without: &str) -> PathBuf {
    let root = root(dir);
    std::fs::remove_file(root.join("skills").join(without)).unwrap();
    root
}

/// [`root`] but for the skills marked for the developer's delivery alone.
fn root_of_the_review(dir: &Path) -> PathBuf {
    let root = root(dir);
    let skills = root.join("skills");
    let marks = std::fs::read_to_string(skills.join("deliveries.json")).unwrap();
    let marks: Value = serde_json::from_str(&marks).unwrap();
    for skill in marks["developer"].as_array().unwrap() {
        std::fs::remove_dir_all(skills.join(skill.as_str().unwrap())).unwrap();
    }
    assert!(!skills.join("rust-unsafe").exists());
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

/// The lens answer of a task that read `file` whole.
fn read(file: &Path) -> Value {
    let mut a = lens("x", &[]);
    a["rubricRead"] = json!([file.display().to_string()]);
    a
}

/// A run of the safety and concurrency lenses whose prompts name their topics as skills, as an
/// earlier craft rendered them; its safety lens answered, having read that craft's skill, before the
/// run stopped; resumed under `root`. Returns the run's directory and the resumed step.
fn resumed(repo: &Path, out: &Path, root: &Path) -> (PathBuf, Value) {
    let (run, s) = picked(repo, out, &delivery(), &["safety", "concurrency"]);
    let mut old = state::load(&run).unwrap();
    for t in &mut old.tasks {
        for topic in ["unsafe", "concurrency"] {
            t.prompt = t.prompt.replace(
                &format!("the rust-review/{topic}.md rubric"),
                &format!("the rust-{topic} skill"),
            );
        }
    }
    state::save(&run, &old).unwrap();
    let safety = ids(&s).into_iter().find(|i| i.contains("safety")).unwrap();
    let skill = delivery().join("skills/rust-unsafe/SKILL.md");
    let answered = answers(json!({ safety: read(&skill) }));
    let limit = Said {
        limit: Some("You've hit your limit"),
        ..Said::default()
    };
    let s = step::submit_with(&run, Some(&answered), &limit).unwrap();
    assert_eq!(s["stopped"]["cause"], json!("limit"), "{s}");
    let mut moved = state::load(&run).unwrap();
    moved.context.craft_root = Some(root.display().to_string());
    state::save(&run, &moved).unwrap();
    let resume = Said {
        resume: true,
        ..Said::default()
    };
    let s = step::submit_with(&run, None, &resume).unwrap();
    (run, s)
}

/// The degraded notes of the run once the pending round `s` is answered, the concurrency lens
/// having read `file`.
fn degraded(run: &Path, s: &Value, file: &Path) -> String {
    let mut round = answered(s);
    let id = ids(s).into_iter().find(|i| i.contains("concurrency"));
    round.insert(id.unwrap(), read(file));
    step::submit(run, Some(&round)).unwrap()["degraded"].to_string()
}

#[test]
fn an_older_runs_topic_skill_is_the_topics_rubric_file_where_the_plugin_lacks_the_skill() {
    let repo = fixture(true);
    let out = tempfile::tempdir().unwrap();
    let root = root_of_the_review(out.path());
    let (run, s) = resumed(repo.path(), out.path(), &root);
    let p = prompt(&s, "concurrency");
    let topic = root.join("skills/rust-review/concurrency.md");
    assert!(p.contains("the rust-concurrency skill"), "{p}");
    assert!(p.contains("=== INLINED RUBRIC: rust-review ==="), "{p}");
    assert_eq!(path_of(&p, "rust-concurrency"), Some(topic.clone()), "{p}");
    let notes = degraded(&run, &s, &topic);
    assert!(
        !notes.contains("rubric") && !notes.contains("absolute path"),
        "both lenses read what they were shown, one of them before the plugin moved: {notes}"
    );
}

#[test]
fn an_older_runs_lens_that_did_not_read_the_topics_file_is_named() {
    let repo = fixture(true);
    let out = tempfile::tempdir().unwrap();
    let root = root_of_the_review(out.path());
    let (run, s) = resumed(repo.path(), out.path(), &root);
    let notes = degraded(&run, &s, &root.join("skills/rust-review/SKILL.md"));
    assert!(
        notes.contains("1 lens task(s) named no rubric file they read whole")
            && notes.contains("lens:rust:concurrency r1"),
        "{notes}"
    );
}

#[test]
fn an_older_runs_topic_the_plugin_holds_nowhere_is_named_degraded() {
    let repo = fixture(true);
    let out = tempfile::tempdir().unwrap();
    let root = root_of_the_review(out.path());
    std::fs::remove_file(root.join("skills/rust-review/concurrency.md")).unwrap();
    let (run, s) = resumed(repo.path(), out.path(), &root);
    let p = prompt(&s, "concurrency");
    assert!(
        p.contains("- `rust-concurrency`: no absolute path is known to this run"),
        "{p}"
    );
    let notes = degraded(&run, &s, &root.join("skills/rust-review/SKILL.md"));
    assert!(
        notes.contains("could not be named by an absolute path")
            && notes.contains("`rust-concurrency`"),
        "{notes}"
    );
}

/// The stored prompt of a binary before the topics' rubric files: its state is of a format this
/// binary refuses, so the prompt is read out of it, not the run resumed.
#[test]
fn a_stored_older_prompts_topic_skill_is_found_in_the_topics_rubric_file() {
    let out = tempfile::tempdir().unwrap();
    let root = root_of_the_review(out.path());
    let stored = include_str!("fixtures/old-run/state.json");
    let stored: Value = serde_json::from_str(stored).unwrap();
    let task = stored["tasks"].as_array().unwrap().iter();
    let prompt = task
        .filter(|t| t["id"] == json!("lens-rust-performance-r1"))
        .find_map(|t| t["prompt"].as_str())
        .unwrap();
    assert!(prompt.contains("the rust-performance skill"), "{prompt}");
    let ctx = prompts::PromptContext {
        craft_root: Some(root.display().to_string()),
        ..prompts::PromptContext::default()
    };
    let block = prompts::skills::block(&ctx, prompt);
    assert_eq!(
        path_of(&block, "rust-performance"),
        Some(root.join("skills/rust-review/performance.md")),
        "{block}"
    );
}
