//! A finding's prose that reads like a skill name binds no rubric the installation lacks.

use super::*;

#[test]
fn a_verifier_of_a_finding_naming_the_owning_skill_is_not_incomplete() {
    let s = scratch(&["tool.py"]);
    let w = Fake::default();
    let step = open(&s, args(None), &w);
    let tasks = ids(&step);
    let mut f = finding("High", "tool.py");
    f["why"] = json!("the owning skill decides this, as the rust skill says");
    answer(&s.run, &tasks[0], &found(&[f]));
    for id in &tasks[1..] {
        answer(&s.run, id, &found(&[]));
    }
    let verify = next(&s.run, &w, &Said::default());
    let state = crate::state::load(&s.run).unwrap();
    let task = state
        .tasks
        .iter()
        .find(|t| t.id == ids(&verify)[0])
        .unwrap();
    assert!(task.prompt.contains("the owning skill"), "{}", task.prompt);
    assert!(task.marks.rubric_missing.is_empty(), "{:?}", task.marks);
    answer(
        &s.run,
        &task.id,
        &json!({"verdicts": [{"index": 0, "refuted": false, "citedLineMatches": true,
            "reachable": true, "premiseSupported": true, "behaviourIntended": false, "narrowEdgeCase": false, "testStrengthOnly": false,
            "harmSupported": true, "confirmedHarmLevel": "outage", "reason": "observed"}]}),
    );
    let done = next(&s.run, &w, &Said::default());
    assert_eq!(done["verdict"], "Block", "{done}");
}

/// Whether a pending rust lens of the run at `run` misses the installation's `skill`.
fn misses(run: &std::path::Path, skill: &str) -> bool {
    let state = crate::state::load(run).unwrap();
    let lens = state
        .tasks
        .iter()
        .find(|t| matches!(&t.kind, crate::kind::AuditKind::Lens { profile, .. } if profile == "rust"))
        .unwrap();
    lens.marks
        .rubric_missing
        .iter()
        .any(|m| m.contains(&format!("skills/{skill}/SKILL.md")))
}

#[test]
fn a_skill_the_lens_template_names_is_required_though_the_installation_lacks_it() {
    let s = scratch(&["lib.rs"]);
    let w = Fake::default();
    let (d, root) = super::root::installation();
    std::fs::remove_dir_all(d.path().join("skills/rust-navigation")).unwrap();
    let mut a = args(None);
    a.craft_root = Some(root);
    let step = open(&s, a, &w);
    assert!(misses(&s.run, "rust-navigation"));
    clean(&s.run, &step);
    let done = next(&s.run, &w, &Said::default());
    assert_eq!(done["verdict"], "INCOMPLETE", "{done}");
}

#[test]
fn a_resume_onto_an_installation_lacking_a_template_skill_keeps_it_required() {
    let s = scratch(&["lib.rs"]);
    let w = Fake::default();
    open(&s, args(None), &w);
    assert!(!misses(&s.run, "rust-navigation"));
    let (d, root) = super::root::installation();
    std::fs::remove_dir_all(d.path().join("skills/rust-navigation")).unwrap();
    let said = Said {
        resume: true,
        craft_root: Some(&root),
        ..Said::default()
    };
    let again = next(&s.run, &w, &said);
    assert!(!ids(&again).is_empty(), "{again}");
    assert!(misses(&s.run, "rust-navigation"));
}
