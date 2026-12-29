use craft_review::profile::Profile;
use craft_review::prompts::PromptContext;
use craft_step::Model;

use super::{lens_prompt, lens_schema, written};
use crate::batch::Tracked;
use crate::kind::AuditKind;
use crate::state::Task;

mod dimension;
mod rendered;
mod scope;

/// What every judging prompt of an audit says of a broken form rule of the repository, and the
/// route of any other written rule (realm @nick/craft, node #876).
const REPO_RULE_LINE: &str = "allows at most Medium here and alone never blocks the audit: name its `harmLevel` `repo-rule`, cite the rule in `repoRule` and set `repoRule.form` to true. Any other written rule — what the code must do, such as a migration that must be reversible or an input that must be validated — is judged as HARM says: `repo-rule` citing it in `repoRule` with `form` false or left out, and it may be High.";

pub(super) fn ctx(root: Option<String>) -> PromptContext {
    PromptContext {
        repo: "/the/repo".into(),
        craft_root: root,
        installed_only: true,
        ..PromptContext::default()
    }
}

fn checkout() -> String {
    format!(
        "{}/../../../integrations/claude-code",
        env!("CARGO_MANIFEST_DIR")
    )
}

fn files() -> Vec<Tracked> {
    vec![
        Tracked {
            path: "src/a.rs".into(),
            bytes: 40,
        },
        Tracked {
            path: "src/b.rs".into(),
            bytes: 2,
        },
    ]
}

#[test]
fn a_cited_rule_may_say_it_is_a_form_rule_and_need_not() {
    let schema = lens_schema().unwrap();
    let rule = &schema["properties"]["findings"]["items"]["properties"]["repoRule"];
    assert_eq!(rule["properties"]["form"]["type"], "boolean", "{rule}");
    assert_eq!(
        rule["required"],
        serde_json::json!(["file", "text"]),
        "{rule}"
    );
}

#[test]
fn a_lens_prompt_names_its_whole_files_its_brief_and_rubric_and_no_diff() {
    let rust = Profile::load("rust").unwrap();
    let lens = rust.lens("safety").unwrap();
    let p = lens_prompt(&ctx(None), &rust, lens, &files(), &[]).unwrap();
    assert!(
        p.starts_with("WORKING DIRECTORY: this audit targets the repository at '/the/repo'"),
        "{p}"
    );
    assert!(
        p.contains("**safety** lens of an audit of a whole project's Rust code"),
        "{p}"
    );
    assert!(p.contains("FILES (2 file(s), 42 bytes)"), "{p}");
    assert!(
        p.contains("- `src/a.rs` (40 bytes)\n- `src/b.rs` (2 bytes)"),
        "{p}"
    );
    let brief = craft_review::content::text(&lens.brief).unwrap();
    assert!(p.contains(&brief), "the brief is carried whole");
    assert!(
        p.contains("the rust-review skill") && p.contains("the rust-navigation skill"),
        "{p}"
    );
    assert!(
        p.contains("from the rust-review skill's rules.md") && !p.contains("from the inlined"),
        "audit lens ruleId must point to installed rules.md, not an inlined catalog: {p}"
    );
    assert!(p.contains("REVIEW RULES (all languages)"), "{p}");
    assert!(p.contains(REPO_RULE_LINE), "{p}");
    assert!(!p.contains("git diff") && !p.contains("{{"), "{p}");
}

/// A lens the Rust profile refines carries the general brief and the Rust refinement (realm
/// @nick/craft, node #845).
#[test]
fn a_refined_lens_carries_the_general_brief_and_its_refinement() {
    let rust = Profile::load("rust").unwrap();
    let lens = rust.lens("errors").unwrap();
    let p = lens_prompt(&ctx(None), &rust, lens, &files(), &[]).unwrap();
    for brief in ["lens-briefs/general-errors", "lens-briefs/rust-errors"] {
        let text = craft_review::content::text(brief).unwrap();
        assert!(p.contains(&text), "{brief}: {p}");
    }
}

#[test]
fn a_lens_with_a_catalogue_carries_it_and_a_profile_without_a_rule_catalog_says_so() {
    let rust = Profile::load("rust").unwrap();
    let rec = lens_prompt(
        &ctx(None),
        &rust,
        rust.lens("reconciler").unwrap(),
        &files(),
        &[],
    )
    .unwrap();
    assert!(rec.contains("RACE CATALOGUE"), "{rec}");
    let general = Profile::load("general").unwrap();
    let p = lens_prompt(
        &ctx(None),
        &general,
        general.lens("errors").unwrap(),
        &files(),
        &[],
    )
    .unwrap();
    assert!(p.contains("this profile has no rule catalog"), "{p}");
    assert!(!p.contains("LSP"), "{p}");
}

#[test]
fn a_written_task_points_at_the_skill_files_it_names_and_at_saying_it_could_not_look() {
    let rust = Profile::load("rust").unwrap();
    let c = ctx(Some(checkout()));
    let prompt = lens_prompt(&c, &rust, rust.lens("safety").unwrap(), &files(), &[]).unwrap();
    let kind = AuditKind::Lens {
        profile: "rust".into(),
        lens: "safety".into(),
        batch: 0,
    };
    let mut task = Task::new(
        "l".into(),
        "l".into(),
        prompt.clone(),
        Model::Opus,
        lens_schema().unwrap(),
        kind,
    );
    super::rubric::bind(&c, &mut task, &prompt);
    let w = written(&c, &task).unwrap();
    assert!(
        w.contains("SKILL FILES:") && w.contains("skills/rust-review/SKILL.md"),
        "{w}"
    );
    assert!(w.contains("couldNotLook"), "{w}");
    assert!(
        w.contains("RUBRIC SCOPE: ") && w.contains("Run no such gate"),
        "{w}"
    );
}

/// A dimension runs the tools its prompt names and a verifier re-runs one on its cited file: neither
/// is told the lens's note on the rubric's gate.
#[test]
fn only_a_lens_is_told_its_rubrics_gate_is_not_its_own() {
    let c = ctx(Some(checkout()));
    for kind in [
        AuditKind::Verify {
            profile: "rust".into(),
            findings: vec![0],
        },
        AuditKind::Dimension {
            name: "rust-security".into(),
        },
        AuditKind::Dimension {
            name: "rust-miri".into(),
        },
    ] {
        let prompt = "Load the rust-security skill for its rubric.";
        let mut task = Task::new(
            "d".into(),
            "d".into(),
            prompt.into(),
            Model::Opus,
            lens_schema().unwrap(),
            kind,
        );
        super::rubric::bind(&c, &mut task, prompt);
        let w = written(&c, &task).unwrap();
        assert!(w.contains("SKILL FILES:"), "{w}");
        assert!(
            !w.contains("RUBRIC SCOPE") && !w.contains("Run no such gate"),
            "{w}"
        );
    }
}

#[test]
fn an_audit_without_its_installation_does_not_offer_other_rubric_copies() {
    let c = ctx(None);
    let mut task = Task::new(
        "d".into(),
        "d".into(),
        "Load the rust-testing skill.".into(),
        Model::Opus,
        lens_schema().unwrap(),
        AuditKind::Dimension {
            name: "rust-tests-cov".into(),
        },
    );
    super::rubric::bind(&c, &mut task, "");
    let text = written(&c, &task).unwrap();
    assert!(!text.contains("CLAUDE_PLUGIN_ROOT"), "{text}");
    assert!(text.contains("INCOMPLETE"), "{text}");
    assert!(text.contains("only from the craft installation"), "{text}");
}
