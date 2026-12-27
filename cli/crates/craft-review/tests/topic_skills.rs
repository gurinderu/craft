//! The Rust safety, concurrency and performance lenses load their topic's rubric file beside the
//! rubric (realm @nick/craft, nodes #931 and #977): each lens's prompt names the file by its
//! absolute path, each topic's file holds what its lens relies on, and the rubric check still reads
//! a lens's `rubricRead`.

mod common;

use common::catalogue::skill_file;
use common::topic::{delivery, path_of, picked, prompt};
use common::{fixture, git, ids, lens};
use craft_review::step;
use serde_json::json;

/// Each lens that loads a topic, with its topic's file.
const TOPICS: [(&str, &str); 3] = [
    ("safety", "rust-review/unsafe.md"),
    ("concurrency", "rust-review/concurrency.md"),
    ("performance", "rust-review/performance.md"),
];

#[test]
fn each_topic_lens_carries_its_topics_rubric_file() {
    let repo = fixture(true);
    // A small plan keeps the performance lens only where the diff shows it something to judge.
    std::fs::write(
        repo.path().join("src/hot.rs"),
        "pub fn all(xs: &[String]) -> Vec<String> {\n    let mut out = Vec::new();\n    for x in xs {\n        out.push(x.clone());\n    }\n    out\n}\n",
    )
    .unwrap();
    git(repo.path(), &["add", "."]);
    git(repo.path(), &["commit", "-qm", "feat: all"]);
    for (lens, file) in TOPICS {
        let out = tempfile::tempdir().unwrap();
        let (_, s) = picked(repo.path(), out.path(), &delivery(), &[lens]);
        let p = prompt(&s, lens);
        assert!(p.contains(&format!("the {file} rubric")), "{lens}: {p}");
        let path = path_of(&p, file).unwrap_or_else(|| panic!("{lens}: no `{file}` in {p}"));
        assert!(path.is_absolute() && path.is_file(), "{lens}: {path:?}");
        assert_eq!(
            path.canonicalize().unwrap(),
            delivery().join("skills").join(file).canonicalize().unwrap(),
            "{lens}"
        );
        assert!(
            p.contains("=== INLINED RUBRIC: rust-review ==="),
            "{lens}: the rubric stays inlined: {p}"
        );
        for (_, other) in TOPICS.iter().filter(|(l, _)| *l != lens) {
            assert!(path_of(&p, other).is_none(), "{lens} names `{other}`: {p}");
        }
        let p = prompt(&s, "correctness");
        assert!(
            !p.contains("SKILL FILES:"),
            "a lens with no topic file loads none: {p}"
        );
    }
}

/// A phrase of each part a topic's file was put together from: a part left out is a rule its lens,
/// its audit dimension or a fix pointer no longer finds.
#[test]
fn each_topics_file_holds_every_part_of_its_topic() {
    for (topic, parts) in [
        (
            "architecture",
            &[
                "## The dependency rule",
                "Ports are traits the domain owns",
                "Outbound adapter",
                "Event sourcing",
            ][..],
        ),
        (
            "concurrency",
            &[
                "## `Send` and `Sync`",
                "Avoiding deadlock",
                "Never hold a lock across `.await`",
                "`CancellationToken`",
            ],
        ),
        (
            "ecosystem",
            &[
                "## Choosing a crate",
                "Features — additive, always",
                "Semver discipline",
                "When to extract",
                "Cross-compilation",
                "Monomorphization is a compile-time cost",
            ],
        ),
        (
            "errors",
            &[
                "domain failures vs defects",
                "Libraries — `thiserror`",
                "Retry with backoff",
            ],
        ),
        (
            "idioms",
            &[
                "## Naming conventions",
                "SOLID principles → Rust",
                "Wildcard `match` on a business enum",
            ],
        ),
        (
            "performance",
            &[
                "measure, don't guess",
                "`black_box`",
                "Iterators and bounds checks",
            ],
        ),
        (
            "testing",
            &[
                "## Pick the right tool",
                "Doc tests",
                "Property-based tests",
                "Coverage (`cargo llvm-cov`)",
            ],
        ),
        (
            "traits",
            &[
                "Coherence (the orphan rule)",
                "Object safety",
                "Sealed traits",
            ],
        ),
        (
            "unsafe",
            &["the cardinal sins", "`MaybeUninit`", "Exposing Rust to C"],
        ),
    ] {
        let text = skill_file(&format!("rust-review/{topic}.md"));
        for part in parts {
            assert!(text.contains(part), "{topic}.md lacks {part}");
        }
    }
}

#[test]
fn the_rubric_check_passes_a_lens_that_read_its_files_and_names_one_that_did_not() {
    let repo = fixture(true);
    let out = tempfile::tempdir().unwrap();
    let (run, s) = picked(
        repo.path(),
        out.path(),
        &delivery(),
        &["safety", "concurrency"],
    );
    let file = |name: &str| format!("{}/skills/{name}", delivery().display());
    let mut round = serde_json::Map::new();
    for id in ids(&s) {
        let mut a = lens("x", &[]);
        if id.contains("safety") {
            a["rubricRead"] = json!([file("rust-review/unsafe.md")]);
        } else if id.contains("concurrency") {
            // The rubric it was handed inlined, not the topic file its prompt names.
            a["rubricRead"] = json!([file("rust-review/SKILL.md")]);
        }
        round.insert(id, a);
    }
    let s = step::submit(&run, Some(&round)).unwrap();
    let degraded = s["degraded"].to_string();
    assert!(
        degraded.contains("1 lens task(s) named no rubric file they read whole")
            && degraded.contains("lens:rust:concurrency r1")
            && !degraded.contains("lens:rust:safety"),
        "{degraded}"
    );
}
