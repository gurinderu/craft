//! A dimension's prompt and schema: rendered for every dimension with its scope, the rules, and
//! what the graph or the binary found; its answer the lens's with `evidence` required; a verifier
//! holding an unused-crate candidate told to refute it.

use craft_review::profile::Profile;
use serde_json::json;

mod rust_completeness;
mod topics;

use super::{checkout, ctx};
use crate::dimensions::{Dimensions, GENERAL, RUST};
use crate::prompts::{
    dimension_own, dimension_prompt, dimension_schema, verify_own, verify_prompt, written,
};

fn state(dims: Dimensions) -> crate::state::AuditState {
    let mut s = crate::report::tests::state(&["src/a.rs", "web/b.py"]);
    s.args.paths = vec!["src".into()];
    s.dimensions = Some(dims);
    s
}

#[test]
fn every_dimension_renders_with_its_scope_the_rules_and_the_answer_it_must_give() {
    let s = state(Dimensions::default());
    for name in GENERAL.iter().chain(RUST.iter()) {
        let p = dimension_prompt(&ctx(None), &s, name).unwrap();
        assert!(p.starts_with("WORKING DIRECTORY"), "{name}");
        assert!(p.contains(&format!("the **{name}** dimension")), "{name}");
        assert!(
            p.contains("SCOPE: the git-tracked files of the paths `src`"),
            "{name}"
        );
        assert!(p.contains("REVIEW RULES") && p.contains("HARM"), "{name}");
        assert!(p.contains(super::REPO_RULE_LINE), "{name}");
        assert!(p.contains("EVIDENCE (required field `evidence`"), "{name}");
        assert!(p.contains(&format!("Return {{lens: \"{name}\"")), "{name}");
        assert!(!p.contains("{{"), "{name}: a placeholder left");
    }
    dimension_prompt(&ctx(None), &s, "unknown-dimension").unwrap_err();
}

/// A dimension on one of craft's specialist agents is told that agent's own diff, CI, gate and
/// verdict steps are not its task; one on the host's task agent is told nothing of the kind.
#[test]
fn a_dimension_on_a_specialist_agent_is_told_its_diff_and_verdict_steps_do_not_apply() {
    let s = state(Dimensions::default());
    let mut on_agents = Vec::new();
    for name in GENERAL.iter().chain(RUST.iter()) {
        let p = dimension_prompt(&ctx(None), &s, name).unwrap();
        let own = dimension_own(&ctx(None), name).unwrap();
        match crate::dimensions::spec(name).and_then(|d| d.agent) {
            Some(agent) => {
                let token = serde_json::to_value(agent).unwrap();
                let named = format!("if you run as craft's `{}` agent", token.as_str().unwrap());
                for text in [&p, &own] {
                    assert!(text.contains(&named), "{name}: {text}");
                    assert!(text.contains("there is no diff to take"), "{name}");
                    assert!(text.contains("no verdict or rating of your own"), "{name}");
                    assert!(
                        text.contains("The commands this prompt names are the ones to run"),
                        "{name}"
                    );
                    assert!(!text.contains("no gate to run"), "{name}");
                }
                on_agents.push(*name);
            }
            None => assert!(!p.contains("YOUR AGENT'S OWN STEPS"), "{name}"),
        }
    }
    assert_eq!(
        on_agents,
        [
            "rust-security",
            "rust-miri",
            "rust-crate-decomposition",
            "rust-contracts"
        ]
    );
}

#[test]
fn the_architecture_dimension_rates_a_broken_repository_rule_at_most_medium() {
    let p = dimension_prompt(&ctx(None), &state(Dimensions::default()), "architecture").unwrap();
    assert!(
        p.contains("one that breaks a rule the repository states is at most Medium"),
        "{p}"
    );
    assert!(!p.contains("or breaks a rule the repository states"), "{p}");
}

#[test]
fn the_rust_security_dimension_rates_a_denied_license_by_its_own_harm_not_as_a_repo_rule() {
    let p = dimension_prompt(&ctx(None), &state(Dimensions::default()), "rust-security").unwrap();
    assert!(
        p.contains("A license the project's policy denies (its `deny.toml`, or a policy it writes down) is no form rule of the repository and no `repo-rule` finding"),
        "{p}"
    );
    assert!(p.contains("`harmLevel` `irreversible`"), "{p}");
    assert!(!p.contains("denies breaks a repository rule"), "{p}");
}

#[test]
fn the_scope_counts_files_by_profile_and_names_their_directories() {
    let p = dimension_prompt(&ctx(None), &state(Dimensions::default()), "duplication").unwrap();
    assert!(p.contains("2 file(s): rust 1, general 1"), "{p}");
    assert!(p.contains("`src` (1), `web` (1)"), "{p}");
}

#[test]
fn a_graphed_dimension_is_told_the_graphs_part_or_why_there_is_none() {
    let mut d = Dimensions {
        graph_skipped: "codebase-memory-mcp did not answer".into(),
        ..Dimensions::default()
    };
    let none = dimension_prompt(&ctx(None), &state(d.clone()), "dead-code").unwrap();
    assert!(
        none.contains("CODE GRAPH: none — codebase-memory-mcp did not answer."),
        "{none}"
    );
    d.graph
        .insert("dead-code".into(), "Of 3 audited function(s)".into());
    let part = dimension_prompt(&ctx(None), &state(d.clone()), "dead-code").unwrap();
    assert!(part.contains("function passed by value"), "{part}");
    assert!(part.contains("Of 3 audited function(s)"), "{part}");
    let dup = dimension_prompt(&ctx(None), &state(d), "duplication").unwrap();
    assert!(!dup.contains("CODE GRAPH"), "{dup}");
    let blank =
        dimension_prompt(&ctx(None), &state(Dimensions::default()), "architecture").unwrap();
    assert!(
        blank.contains("CODE GRAPH: none — no graph was read."),
        "{blank}"
    );
}

#[test]
fn a_rust_dimension_is_told_what_the_binary_found_and_holds_no_unlocked_metadata_call() {
    let mut d = Dimensions::default();
    d.facts
        .insert("rust-miri".into(), "src/a.rs holds unsafe".into());
    let s = state(d);
    let miri = dimension_prompt(&ctx(None), &s, "rust-miri").unwrap();
    assert!(
        miri.contains("FOUND BY THE AUDIT (before any agent): src/a.rs holds unsafe"),
        "{miri}"
    );
    for name in RUST {
        let p = dimension_prompt(&ctx(None), &s, name).unwrap();
        for (at, m) in p.match_indices("`cargo metadata") {
            let rest = p.get(at + m.len()..).unwrap_or_default();
            let flagged = [" --locked", " --no-deps", "`"]
                .iter()
                .any(|f| rest.starts_with(f));
            assert!(
                flagged,
                "{name}: {}",
                rest.lines().next().unwrap_or_default()
            );
        }
        assert!(
            p.contains("couldNotLook"),
            "{name}: a missing tool is NOT RUN"
        );
    }
}

#[test]
fn a_dimensions_written_prompt_names_the_skill_files_its_rubric_lives_in() {
    let c = ctx(Some(checkout()));
    let s = state(Dimensions::default());
    let mut task = crate::state::Task::new(
        "dimension-1-architecture".into(),
        "d".into(),
        dimension_prompt(&c, &s, "architecture").unwrap(),
        craft_step::Model::Opus,
        dimension_schema().unwrap(),
        crate::kind::AuditKind::Dimension {
            name: "architecture".into(),
        },
    );
    let own = crate::prompts::dimension_own(&c, "architecture").unwrap();
    crate::prompts::rubric::bind(&c, &mut task, &own);
    let w = written(&c, &task).unwrap();
    assert!(w.contains("skills/refactoring/SKILL.md"), "{w}");
}

#[test]
fn the_answer_schema_is_the_lens_one_with_evidence_required() {
    let s = dimension_schema().unwrap();
    assert_eq!(s["required"], json!(["lens", "findings", "evidence"]));
    assert_eq!(s["properties"]["evidence"]["type"], "string");
    assert!(s["properties"]["blocked"].is_object());
}

#[test]
fn a_verifier_holding_an_unused_crate_candidate_is_told_to_refute_it_and_no_other_is() {
    let rust = Profile::load("rust").unwrap();
    let candidate = json!({"severity": "Low", "title": "unused-dep: x", "file": "Cargo.toml", "line": 3, "why": "w", "source": "rust-unused-crates"});
    let other = json!({"severity": "Medium", "title": "t", "file": "a.rs", "line": 3, "why": "w", "source": "safety"});
    let told = verify_prompt(&ctx(None), &rust, &[&other, &candidate], "").unwrap();
    assert!(told.contains("UNUSED-CRATE CANDIDATES"), "{told}");
    let plain = verify_prompt(&ctx(None), &rust, &[&other], "").unwrap();
    assert!(!plain.contains("UNUSED-CRATE CANDIDATES"), "{plain}");
}

#[test]
fn a_dimensions_own_text_names_the_skills_its_template_names() {
    use craft_review::prompts::skills::mentioned;
    let c = ctx(Some(checkout()));
    let s = state(Dimensions::default());
    for name in GENERAL.iter().chain(RUST.iter()) {
        let own = dimension_own(&c, name).unwrap();
        let full = dimension_prompt(&c, &s, name).unwrap();
        assert!(!mentioned(&own).is_empty(), "{name}: {own}");
        assert_eq!(mentioned(&own), mentioned(&full), "{name}");
    }
}

#[test]
fn a_verifiers_own_text_is_its_template_without_the_findings_prose() {
    let rust = Profile::load("rust").unwrap();
    let f = json!({"severity": "High", "title": "t", "file": "a.rs", "line": 1, "source": "safety",
        "why": "as the rust-review skill says"});
    let own = verify_own(&ctx(None), &rust, &[&f], "").unwrap();
    assert!(own.contains("FINDING 0"), "{own}");
    assert!(own.contains("safety"), "{own}");
    assert!(!own.contains("rust-review skill"), "{own}");
}
