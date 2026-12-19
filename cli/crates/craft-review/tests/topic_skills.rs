//! The Rust safety and concurrency lenses load their topic skill beside the rubric (realm
//! @nick/craft, node #931): each lens's prompt names the skill's file by its absolute path, and the
//! rubric check still reads a lens's `rubricRead`.

mod common;

use common::topic::{delivery, path_of, picked, prompt};
use common::{fixture, ids, lens};
use craft_review::step;
use serde_json::json;

#[test]
fn the_safety_and_concurrency_lenses_carry_their_topic_skills_file() {
    let repo = fixture(true);
    let out = tempfile::tempdir().unwrap();
    let (_, s) = picked(repo.path(), out.path(), &delivery());
    for (lens, skill, other) in [
        ("safety", "rust-unsafe", "rust-concurrency"),
        ("concurrency", "rust-concurrency", "rust-unsafe"),
    ] {
        let p = prompt(&s, lens);
        assert!(p.contains(&format!("the {skill} skill")), "{lens}: {p}");
        let path = path_of(&p, skill).unwrap_or_else(|| panic!("{lens}: no `{skill}` in {p}"));
        assert!(path.is_absolute() && path.is_file(), "{lens}: {path:?}");
        assert_eq!(
            path.canonicalize().unwrap(),
            delivery()
                .join(format!("skills/{skill}/SKILL.md"))
                .canonicalize()
                .unwrap(),
            "{lens}"
        );
        assert!(
            p.contains("=== INLINED RUBRIC: rust-review ==="),
            "{lens}: the rubric stays inlined: {p}"
        );
        assert!(path_of(&p, other).is_none(), "{lens} names `{other}`: {p}");
    }
    let p = prompt(&s, "correctness");
    assert!(
        path_of(&p, "rust-unsafe").is_none() && path_of(&p, "rust-concurrency").is_none(),
        "a lens with no topic skill loads none: {p}"
    );
}

#[test]
fn the_rubric_check_passes_a_lens_that_read_its_files_and_names_one_that_read_none() {
    let repo = fixture(true);
    let out = tempfile::tempdir().unwrap();
    let (run, s) = picked(repo.path(), out.path(), &delivery());
    let skill = |name: &str| format!("{}/skills/{name}/SKILL.md", delivery().display());
    let mut round = serde_json::Map::new();
    for id in ids(&s) {
        let mut a = lens("x", &[]);
        if id.contains("safety") {
            a["rubricRead"] = json!([skill("rust-review"), skill("rust-unsafe")]);
        } else if id.contains("concurrency") {
            a["rubricRead"] = json!([]);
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
