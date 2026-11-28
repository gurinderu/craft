//! Each skill's and agent's frontmatter linted.

use std::fs;

use super::super::frontmatter::{MODEL_PER_CALL, lint_agent, lint_skill};
use super::{get, parse};

#[test]
fn a_skill_is_clean_when_well_formed_and_each_problem_is_named() {
    let lint = |dir: &str, src: &str| lint_skill(dir, parse(src).as_ref());
    assert!(
        lint(
            "rust-review",
            "---\nname: rust-review\ndescription: >-\n  ok\n---\n"
        )
        .is_empty()
    );
    assert_eq!(
        lint(
            "rust-review",
            "---\nname: rust-reviu\ndescription: ok\n---\n"
        ),
        ["name \"rust-reviu\" != dir \"rust-review\""]
    );
    assert_eq!(
        lint("x", "---\nname: x\n---\n"),
        ["missing/empty description"]
    );
    assert_eq!(
        lint("x", "---\nname: x\ndescription:\n---\n"),
        ["missing/empty description"]
    );
    assert_eq!(lint_skill("x", None), ["no frontmatter block"]);
    assert_eq!(lint("x", "---\ndescription: d\n---\n"), ["missing name"]);
}

#[test]
fn a_skill_s_limits_are_64_and_1024_and_inclusive() {
    let lint = |dir: &str, src: &str| lint_skill(dir, parse(src).as_ref());
    let long = "x".repeat(65);
    assert_eq!(
        lint(&long, &format!("---\nname: {long}\ndescription: ok\n---\n")),
        ["name too long (65 > 64 chars)"]
    );
    let desc = "d".repeat(1025);
    assert_eq!(
        lint("x", &format!("---\nname: x\ndescription: {desc}\n---\n")),
        ["description too long (1025 > 1024 chars)"]
    );
    let name = "n".repeat(64);
    let at = format!(
        "---\nname: {name}\ndescription: {}\n---\n",
        "d".repeat(1024)
    );
    assert!(lint(&name, &at).is_empty());
    // UTF-16 units, as JavaScript counts: 513 astral characters are 1026 units, not 513.
    let astral = format!("---\nname: x\ndescription: {}\n---\n", "😀".repeat(513));
    assert_eq!(
        lint("x", &astral),
        ["description too long (1026 > 1024 chars)"]
    );
}

#[test]
fn an_agent_needs_name_description_tools_and_model_each_reported_as_itself() {
    let lint = |base: &str, src: &str| lint_agent(base, parse(src).as_ref());
    let full = "\ntools: [\"Read\"]\nmodel: opus\n---\n";
    assert!(
        lint(
            "rust-reviewer",
            &format!("---\nname: rust-reviewer\ndescription: d{full}")
        )
        .is_empty()
    );
    assert_eq!(
        lint(
            "rust-reviewer",
            "---\nname: rust-reviewer\ndescription: d\n---\n"
        ),
        ["missing tools", "missing model"]
    );
    assert_eq!(lint_agent("a", None), ["no frontmatter block"]);
    assert_eq!(
        lint("a", &format!("---\ndescription: d{full}")),
        ["missing name"]
    );
    assert_eq!(
        lint("a", &format!("---\nname: b\ndescription: d{full}")),
        ["name \"b\" != file \"a\""]
    );
    assert_eq!(
        lint("a", &format!("---\nname: a{full}")),
        ["missing/empty description"]
    );
    let long = "n".repeat(65);
    assert_eq!(
        lint(&long, &format!("---\nname: {long}\ndescription: d{full}")),
        ["name too long (65 > 64 chars)"]
    );
    let name = "n".repeat(64);
    let at = format!("---\nname: {name}\ndescription: {}{full}", "d".repeat(1024));
    assert!(lint(&name, &at).is_empty());
    let over = format!("---\nname: a\ndescription: {}{full}", "d".repeat(1025));
    assert_eq!(
        lint("a", &over),
        ["description too long (1025 > 1024 chars)"]
    );
}

#[test]
fn only_an_agent_whose_launches_each_pass_a_model_may_omit_it_and_such_an_agent_pins_none() {
    let fm = |name: &str| {
        parse(&format!(
            "---\nname: {name}\ndescription: d\ntools: Bash\n---\n"
        ))
    };
    assert!(lint_agent("engine-service", fm("engine-service").as_ref()).is_empty());
    assert!(lint_agent("review-task", fm("review-task").as_ref()).is_empty());
    assert_eq!(
        lint_agent("rust-reviewer", fm("rust-reviewer").as_ref()),
        ["missing model"]
    );
    for (name, _) in MODEL_PER_CALL {
        let path = crate::root().join(format!("integrations/claude-code/agents/{name}.md"));
        let keys = parse(&fs::read_to_string(path).unwrap());
        assert_eq!(
            get(keys.as_ref(), "model"),
            None,
            "{name} is excused from a model, so it pins none"
        );
    }
}
