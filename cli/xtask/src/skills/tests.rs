use std::fs;

use super::Patterns;
use super::frontmatter::{Keys, MODEL_PER_CALL, lint_agent, lint_skill};

mod access;
mod launch;
mod refs;
mod run;

fn parse(src: &str) -> Option<Keys> {
    Patterns::new().unwrap().frontmatter.parse(src)
}

fn get(keys: Option<&Keys>, key: &str) -> Option<String> {
    keys.and_then(|k| k.get(key)).cloned()
}

#[test]
fn reads_inline_scalars() {
    let keys = parse("---\nname: rust-reviewer\nmodel: opus\n---\nbody");
    assert_eq!(get(keys.as_ref(), "name").as_deref(), Some("rust-reviewer"));
    assert_eq!(get(keys.as_ref(), "model").as_deref(), Some("opus"));
}

#[test]
fn collapses_a_folded_block_scalar_and_a_colon_inside_it_is_no_key() {
    let keys = parse("---\nname: x\ndescription: >-\n  first line\n  second line\n---\n");
    assert_eq!(get(keys.as_ref(), "name").as_deref(), Some("x"));
    assert_eq!(
        get(keys.as_ref(), "description").as_deref(),
        Some("first line second line")
    );
    let colon = parse("---\nname: x\ndescription: >-\n  Triggers: review, audit\n---\n");
    assert_eq!(
        get(colon.as_ref(), "description").as_deref(),
        Some("Triggers: review, audit")
    );
}

#[test]
fn no_block_or_one_that_does_not_open_the_file_is_none() {
    assert_eq!(parse("# just a heading\n"), None);
    assert_eq!(parse("intro\n---\nname: x\n---\n"), None);
}

#[test]
fn lines_before_the_first_key_belong_to_none_and_an_empty_block_has_none() {
    assert_eq!(parse("---\n# a comment\n---\n"), Some(Keys::new()));
    assert_eq!(
        parse("---\n  stray\nname: x\n---\n"),
        Some(Keys::from([("name".to_owned(), "x".to_owned())]))
    );
}

#[test]
fn whitespace_collapses_to_one_space_and_a_trailing_blank_line_leaves_none() {
    let keys = parse("---\nname: a   b\ndescription: >-\n  first\n\n---\n");
    assert_eq!(get(keys.as_ref(), "name").as_deref(), Some("a b"));
    assert_eq!(get(keys.as_ref(), "description").as_deref(), Some("first"));
    let crlf = parse("---\r\nname: a\r\ndescription: >-\r\n  one\r\n  two\r\n---\r\n");
    assert_eq!(
        get(crlf.as_ref(), "description").as_deref(),
        Some("one two")
    );
}

#[test]
fn only_a_bare_block_indicator_is_dropped() {
    let desc = |v: &str| {
        get(
            parse(&format!("---\ndescription: {v}\n  more\n---\n")).as_ref(),
            "description",
        )
    };
    assert_eq!(desc(">").as_deref(), Some("more"));
    assert_eq!(desc("|+").as_deref(), Some("more"));
    assert_eq!(desc("|-").as_deref(), Some("more"));
    assert_eq!(desc(">weird").as_deref(), Some(">weird more"));
    assert_eq!(desc("x >").as_deref(), Some("x > more"));
    assert_eq!(desc(">++").as_deref(), Some(">++ more"));
}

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
