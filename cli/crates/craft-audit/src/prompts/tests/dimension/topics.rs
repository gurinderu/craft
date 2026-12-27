//! Which Rust topic rubric files (`skills/rust-review/<topic>.md`) each audit task is bound to read
//! whole, over this checkout's own skills (realm @nick/craft, node #977): what a dimension or a lens
//! relies on reaches it, and the shared `rust-review` rubric drags no topic into a task that does
//! not name it.

use craft_review::profile::Profile;

use super::{checkout, ctx, dimension_own, dimension_prompt, dimension_schema, state};
use crate::dimensions::{Dimensions, GENERAL, RUST};
use crate::kind::AuditKind;
use crate::prompts::lens_prompt;
use crate::state::Task;

const TOPICS: [&str; 9] = [
    "architecture",
    "concurrency",
    "ecosystem",
    "errors",
    "idioms",
    "performance",
    "testing",
    "traits",
    "unsafe",
];

/// The topics whose file a task of `prompt`, craft's own part of it `own`, must read whole.
fn bound(prompt: String, own: &str, kind: AuditKind) -> Vec<&'static str> {
    let mut task = Task::new(
        "t".into(),
        "t".into(),
        prompt,
        craft_step::Model::Opus,
        dimension_schema().unwrap(),
        kind,
    );
    crate::prompts::rubric::bind(&ctx(Some(checkout())), &mut task, own);
    assert!(task.marks.rubric_missing.is_empty(), "{:?}", task.marks);
    let files = &task.marks.rubric_files;
    TOPICS
        .into_iter()
        .filter(|t| {
            let file = format!("skills/rust-review/{t}.md");
            files.iter().any(|f| f.ends_with(&file))
        })
        .collect()
}

#[test]
fn every_dimension_reads_the_topics_it_judges_by_and_no_other() {
    let c = ctx(Some(checkout()));
    let s = state(Dimensions::default());
    for name in GENERAL.iter().chain(RUST.iter()) {
        let want: &[&str] = match *name {
            "rust-miri" => &["unsafe"],
            // The ecosystem rubric links the performance one, as its topic did.
            "rust-semver"
            | "rust-build-matrix"
            | "rust-deps"
            | "rust-unused-crates"
            | "rust-crate-decomposition" => &["ecosystem", "performance"],
            // The idioms rubric links the traits one, as its topic did.
            "rust-tests-cov" => &["idioms", "testing", "traits"],
            "rust-contracts" => &["errors", "traits"],
            _ => &[],
        };
        let prompt = dimension_prompt(&c, &s, name).unwrap();
        let own = dimension_own(&c, name).unwrap();
        let kind = AuditKind::Dimension {
            name: (*name).to_owned(),
        };
        assert_eq!(bound(prompt, &own, kind), want, "{name}");
    }
}

#[test]
fn every_rust_lens_reads_the_topic_its_brief_names_and_no_other() {
    let c = ctx(Some(checkout()));
    let rust = Profile::load("rust").unwrap();
    for lens in &rust.lenses {
        let want: &[&str] = match lens.id.as_str() {
            "safety" => &["unsafe"],
            "concurrency" => &["concurrency"],
            "performance" => &["performance"],
            _ => &[],
        };
        let prompt = lens_prompt(&c, &rust, lens, &super::super::files(), &[]).unwrap();
        let kind = AuditKind::Lens {
            profile: "rust".into(),
            lens: lens.id.clone(),
            batch: 0,
        };
        assert_eq!(bound(prompt.clone(), &prompt, kind), want, "{}", lens.id);
    }
}
