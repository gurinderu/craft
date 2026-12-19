//! What one check's prompt says once and what it says for each language's files (realm
//! @nick/craft, node #845).

use super::merged_lens_prompt;
use super::vars::one_value;
use crate::plan::Plan;
use crate::profile::Profile;
use crate::prompts::{LensIn, PromptContext};

pub(super) fn plan() -> Plan {
    Plan {
        size_bucket: "small".into(),
        lenses: Vec::new(),
        max_rounds: 1,
        verify_votes: 1,
        is_library: false,
        security_sensitive: false,
        intent: String::new(),
        spec: String::new(),
        churn: Vec::new(),
        repo_rules: Vec::new(),
        surface_dropped: Vec::new(),
        light_skipped: Vec::new(),
        metrics_dropped: Vec::new(),
        signal_skipped: Vec::new(),
        profile_off: Vec::new(),
        allowed: None,
        data_skipped: Vec::new(),
        data_files: Vec::new(),
    }
}

/// The general profile as another language that shares its rubric and loads no navigation skill.
fn other() -> Profile {
    let mut p = Profile::load("general").unwrap();
    p.id = "other".into();
    p.lang = "Other".into();
    p
}

#[test]
fn a_metrics_check_judges_the_functions_of_every_members_part() {
    let measured = crate::complexity::tests::measured;
    let ctx = PromptContext {
        consumers: crate::consumers::Consumers {
            graph_indexed: true,
            metrics: vec![
                measured("src/a.rs", "f"),
                measured("web/app.ts", "g"),
                measured("docs/x.py", "h"),
            ],
            ..Default::default()
        },
        ..PromptContext::fixture("/work/repo", "main")
    };
    let (rust, general) = (Profile::rust().unwrap(), Profile::load("general").unwrap());
    let plan = plan();
    let (rs, gs) = (rust.pathspec(&[]), general.pathspec(&["web/app.ts".into()]));
    let at = |profile, pathspec| LensIn {
        profile,
        lens: "complexity",
        plan: &plan,
        pathspec,
        prior: "none yet",
    };
    let p = merged_lens_prompt(&ctx, &[at(&rust, &rs), at(&general, &gs)], None).unwrap();
    assert!(
        p.contains("`src/a.rs:") && p.contains("`web/app.ts:"),
        "{p}"
    );
    assert!(!p.contains("docs/x.py"), "no other part's function: {p}");
    assert!(p.contains("-- '*.rs' ':(literal)web/app.ts'"), "{p}");
}

#[test]
fn a_rubric_every_member_shares_is_inlined_once_and_distinct_rubrics_join_cleanly() {
    let (general, alike) = (Profile::load("general").unwrap(), other());
    let plan = plan();
    let at = |profile| LensIn {
        profile,
        lens: "errors",
        plan: &plan,
        pathspec: "",
        prior: "none yet",
    };
    let shared =
        merged_lens_prompt(&PromptContext::default(), &[at(&general), at(&alike)], None).unwrap();
    assert_eq!(
        shared
            .matches("=== INLINED RUBRIC: review-rules ===")
            .count(),
        2,
        "review-rules Tier 0 + general Tier 1 each once, never duplicated per member"
    );
    let rust = Profile::rust().unwrap();
    let mixed =
        merged_lens_prompt(&PromptContext::default(), &[at(&rust), at(&general)], None).unwrap();
    assert!(mixed.contains("\n=== INLINED RUBRIC: rust-review ===\n"));
    assert!(mixed.contains("\n=== INLINED RUBRIC: rust-navigation ===\n"));

    // Merging `sql-queries` across rust (sql-review + rust-navigation) and general (sql-review)
    // must emit the shared `sql-review` block once rather than duplicating it.
    let sql_at = |profile| LensIn {
        profile,
        lens: "sql-queries",
        plan: &plan,
        pathspec: "",
        prior: "none yet",
    };
    let sql_merged = merged_lens_prompt(
        &PromptContext::default(),
        &[sql_at(&rust), sql_at(&general)],
        None,
    )
    .unwrap();
    assert_eq!(
        sql_merged
            .matches("=== INLINED RUBRIC: sql-review ===")
            .count(),
        1,
        "shared sql-review rubric must be deduplicated across merged profiles"
    );
    assert_eq!(
        sql_merged
            .matches("=== INLINED RUBRIC: rust-navigation ===")
            .count(),
        1,
    );

    // Mixing an inlined profile with an uncompiled disk-load profile keeps both rubrics and
    // prefers the disk-load `rubricInstruction` so the lens does not skip `SKILL FILES`.
    let mut custom = Profile::load("general").unwrap();
    custom.id = "custom".into();
    custom.lang = "Custom".into();
    custom.rubric_skill = "custom-rubric".into();
    let mixed_fallback =
        merged_lens_prompt(&PromptContext::default(), &[at(&rust), at(&custom)], None).unwrap();
    assert!(mixed_fallback.contains("=== INLINED RUBRIC: rust-review ==="));
    assert!(mixed_fallback.contains("Load the custom-rubric skill for the rubric."));
    assert!(
        mixed_fallback.contains("before judging, read each rubric file the SKILL FILES block"),
        "mixed inlined+external merged prompt must keep disk-load rubricInstruction"
    );
    merged_lens_prompt(&PromptContext::default(), &[], None).unwrap_err();
}

#[test]
fn what_one_member_carries_is_carried_once_and_the_rest_said_for_each_language() {
    let langs = ["Rust", "source"];
    assert_eq!(
        one_value("consumers", &langs, &["", "CONSUMERS"]),
        "CONSUMERS"
    );
    assert_eq!(one_value("mutants", &langs, &["MUTANTS", ""]), "MUTANTS");
    assert_eq!(one_value("design", &langs, &["a", "b"]), "a\nb");
    assert_eq!(
        one_value("navUse", &langs, &["Use", "Load x; use"]),
        "Load x; use"
    );
    assert_eq!(one_value("rubricSkill", &langs, &["r", "s"]), "r or s");
    assert_eq!(
        one_value("newSurface", &langs, &["fn", "class"]),
        "fn (in the Rust files); class (in the source files)"
    );
    assert_eq!(
        one_value("ruleId", &langs, &["A", ""]),
        "For the Rust files: A",
        "an empty value is said for no language"
    );
    assert_eq!(
        one_value("lang", &langs, &["Rust", "source"]),
        "Rust and source"
    );
    assert_eq!(one_value("anything", &langs, &["same", "same"]), "same");
}
