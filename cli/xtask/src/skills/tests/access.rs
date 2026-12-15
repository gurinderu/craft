use std::fs;
use std::path::Path;

use tempfile::TempDir;

use super::super::Patterns;
use super::super::access::{Access, named_skills};
use crate::scratch::{dir, put};

fn access() -> Access {
    Access::new().unwrap()
}

fn skills(s: &[&str]) -> Vec<String> {
    s.iter().map(|s| (*s).to_owned()).collect()
}

/// A plugin root holding `skills/rust-review/SKILL.md` only.
fn fake_root() -> TempDir {
    let d = dir();
    put(d.path(), "skills/rust-review/SKILL.md", "# x\n");
    d
}

#[test]
fn the_skill_tool_is_read_from_a_list_or_a_comma_string_not_from_a_longer_name() {
    assert!(access().has_skill_tool("[\"Read\", \"Skill\"]"));
    assert!(access().has_skill_tool("Bash, Skill"));
    assert!(access().has_skill_tool("Skill"));
    assert!(!access().has_skill_tool("[\"Read\", \"Grep\", \"Glob\", \"Bash\"]"));
    assert!(!access().has_skill_tool("SkillSearch"));
    assert!(!access().has_skill_tool("NoSkill"));
}

#[test]
fn a_skill_is_named_by_craft_or_by_skill_after_it_and_a_longer_name_does_not_count() {
    let s = skills(&["rust-review", "review", "rust-navigation"]);
    assert_eq!(
        named_skills("apply the `rust-review` skill's rubric", &s),
        ["rust-review"]
    );
    assert_eq!(
        named_skills("per the rust-navigation skill, see craft:review", &s),
        ["review", "rust-navigation"]
    );
    assert!(named_skills("the rust-review workflow", &s).is_empty());
    assert!(named_skills("see craft:reviewer and the x-review skill", &s).is_empty());
    assert_eq!(named_skills("the review's skill", &s), ["review"]);
    assert_eq!(
        named_skills("rust-navigation skill first", &s),
        ["rust-navigation"]
    );
    assert_eq!(named_skills("the review` skill", &s), ["review"]);
}

#[test]
fn a_skill_is_named_by_either_plugin_prefix_the_split_gives_it() {
    let s = skills(&["rust-review", "review"]);
    assert_eq!(named_skills("load craft-review:review", &s), ["review"]);
    assert_eq!(
        named_skills("then craft-developer:rust-review", &s),
        ["rust-review"]
    );
    assert!(named_skills("see craft-review:reviewer", &s).is_empty());
    assert!(named_skills("see craft-reviews:review", &s).is_empty());
}

#[test]
fn a_plugin_prefix_counts_only_where_no_name_runs_into_it() {
    let s = skills(&["review"]);
    for text in [
        "see minecraft:review",
        "see xcraft-review:review",
        "see my-craft:review",
        "see 2craft-developer:review",
        "see Xcraft:review",
        "see my_craft:review",
    ] {
        assert!(named_skills(text, &s).is_empty(), "{text}");
    }
    for text in [
        "craft:review",
        "(craft:review)",
        "`craft-review:review`",
        "see/craft-developer:review",
    ] {
        assert_eq!(named_skills(text, &s), ["review"], "{text}");
    }
}

#[test]
fn a_backticked_skill_name_alone_counts_as_the_bodies_listed_them() {
    let s = skills(&[
        "nix-flakes",
        "nix-packaging",
        "nix-dev-env",
        "nixos",
        "rust-architecture",
        "rust-architecture-review",
    ]);
    let nix = "Reach for the domain skills\n(`nix-flakes`, `nix-packaging`, `nix-dev-env`, `nixos`) when a finding needs their depth.";
    assert_eq!(
        named_skills(nix, &s),
        ["nix-dev-env", "nix-flakes", "nix-packaging", "nixos"]
    );
    let arch = "For the design\n   vocabulary (ports, adapters, the domain rule, when NOT to abstract) cite\n   `rust-architecture`.";
    assert_eq!(named_skills(arch, &s), ["rust-architecture"]);
    let root = fake_root();
    assert_eq!(access().problems(arch, "Read", &s, &[root.path()]).len(), 1);
    assert!(named_skills("a `nix-flakes/anatomy.md` file", &s).is_empty());
}

#[test]
fn plugin_paths_are_the_literal_ones_templates_left_out() {
    assert_eq!(
        access().plugin_paths("read `${CLAUDE_PLUGIN_ROOT}/skills/a/SKILL.md` or `${CLAUDE_PLUGIN_ROOT}/skills/<name>/SKILL.md`"),
        ["skills/a/SKILL.md"]
    );
    assert_eq!(
        access().plugin_paths("${CLAUDE_PLUGIN_ROOT}/a.md, (${CLAUDE_PLUGIN_ROOT}/b.md) '${CLAUDE_PLUGIN_ROOT}/c.md'\u{FEFF}"),
        ["a.md", "b.md", "c.md"]
    );
}

#[test]
fn an_agent_with_no_skill_tool_told_to_load_a_skill_by_name_alone_is_refused() {
    let root = fake_root();
    let errs = access().problems(
        "load the `rust-review` skill",
        "[\"Read\"]",
        &skills(&["rust-review"]),
        &[root.path()],
    );
    assert_eq!(
        errs,
        [
            "names the rust-review skill but has no Skill tool and no ${CLAUDE_PLUGIN_ROOT}/skills/rust-review/SKILL.md path"
        ]
    );
}

#[test]
fn naming_the_file_the_plugin_ships_passes_and_a_path_it_does_not_ship_is_refused() {
    let root = fake_root();
    let ok = "the `rust-review` skill — read `${CLAUDE_PLUGIN_ROOT}/skills/rust-review/SKILL.md`";
    assert!(
        access()
            .problems(ok, "[\"Read\"]", &skills(&["rust-review"]), &[root.path()])
            .is_empty()
    );
    let gone = access().problems(
        "read `${CLAUDE_PLUGIN_ROOT}/skills/gone/SKILL.md`",
        "Read, Skill",
        &[],
        &[root.path()],
    );
    assert_eq!(
        gone,
        ["${CLAUDE_PLUGIN_ROOT}/skills/gone/SKILL.md does not exist in the plugin"]
    );
}

#[test]
fn a_path_is_found_under_any_of_the_roots_it_may_be_in() {
    let body = "read `${CLAUDE_PLUGIN_ROOT}/skills/rust-review/SKILL.md`";
    let (root, empty) = (fake_root(), dir());
    assert!(
        access()
            .problems(body, "Read", &[], &[root.path()])
            .is_empty()
    );
    assert!(
        access()
            .problems(body, "Read", &[], &[empty.path(), root.path()])
            .is_empty()
    );
    assert_eq!(
        access().problems(body, "Read", &[], &[empty.path()]).len(),
        1
    );
}

#[test]
fn an_agent_with_the_skill_tool_may_load_a_skill_by_name() {
    let root = fake_root();
    let errs = access().problems(
        "load the `rust-review` skill",
        "Read, Skill",
        &skills(&["rust-review"]),
        &[root.path()],
    );
    assert!(errs.is_empty());
}

#[test]
fn every_shipped_claude_code_agent_reaches_each_skill_its_body_names() {
    let root = crate::root();
    let delivery = root.join("integrations/claude-code");
    let shipped: Vec<String> = fs::read_dir(root.join("skills"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|s| root.join("skills").join(s).join("SKILL.md").exists())
        .collect();
    let patterns = Patterns::new().unwrap();
    let agents: Vec<_> = fs::read_dir(delivery.join("agents"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    assert!(!agents.is_empty());
    for f in agents
        .iter()
        .filter(|f| f.extension().is_some_and(|e| e == "md"))
    {
        let src = fs::read_to_string(f).unwrap();
        let body = patterns.strip.replace(&src, "");
        let keys = patterns.frontmatter.parse(&src);
        let tools = keys
            .as_ref()
            .and_then(|k| k.get("tools"))
            .cloned()
            .unwrap_or_default();
        let roots: [&Path; 2] = [&delivery, &root];
        assert_eq!(
            patterns.access.problems(&body, &tools, &shipped, &roots),
            Vec::<String>::new(),
            "{}",
            f.display()
        );
    }
}
