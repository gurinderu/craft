use super::named::{named_in_host_skill, named_in_string, paths_in, should_scan_skill};
use super::{Marks, Named, mark_problems, named_problems, read_marks};

fn skills(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| (*n).to_owned()).collect()
}

const FILE: &str =
    r#"{"review": ["craft", "rust-review"], "both": ["refactoring"], "developer": ["rust-web"]}"#;

fn marks() -> Marks {
    let (marks, form) = read_marks(FILE);
    assert!(form.is_empty(), "{form:?}");
    marks
}

#[test]
fn a_whole_file_reads_each_skill_under_its_group() {
    let m = marks();
    assert_eq!(m.get("craft"), Some(&vec!["review"]));
    assert_eq!(m.get("refactoring"), Some(&vec!["both"]));
    assert_eq!(m.get("rust-web"), Some(&vec!["developer"]));
    let all = skills(&["craft", "refactoring", "rust-review", "rust-web"]);
    assert!(mark_problems(&m, &all).is_empty());
}

#[test]
fn a_file_not_of_the_three_sorted_lists_is_refused_naming_what_is_wrong() {
    let form = |t: &str| read_marks(t).1;
    assert!(
        form("[")
            .first()
            .is_some_and(|p| p.starts_with("not JSON: "))
    );
    assert_eq!(form("[]"), ["not an object of groups"]);
    assert_eq!(
        form(r#"{"review": [], "both": [], "developer": [], "extra": ["x"]}"#),
        ["unknown group `extra` — a skill is marked review, both or developer"]
    );
    assert_eq!(
        form(r#"{"review": [], "developer": []}"#),
        ["no list `both`"]
    );
    assert_eq!(
        form(r#"{"review": ["b", "a"], "both": [1], "developer": "x"}"#),
        [
            "`review` is not sorted",
            "`both` holds 1, not a skill name",
            "no list `developer`"
        ]
    );
}

#[test]
fn a_skill_unmarked_marked_twice_or_marked_without_its_directory_is_refused_by_name() {
    let (m, _) = read_marks(
        r#"{"review": ["craft", "craft"], "both": ["refactoring"], "developer": ["refactoring", "zzz"]}"#,
    );
    let got = mark_problems(&m, &skills(&["craft", "refactoring", "specs"]));
    assert_eq!(
        got,
        [
            "skill `specs` carries no delivery mark — list it under review, both or developer",
            "skill `craft` is marked 2 times (review, review) — each skill is marked once",
            "skill `refactoring` is marked 2 times (both, developer) — each skill is marked once",
            "`zzz` is marked, but skills/zzz holds no SKILL.md",
        ]
    );
}

#[test]
fn a_skill_named_that_only_the_developer_delivery_carries_or_none_marks_is_refused_at_its_place() {
    let named = |place: &str, skill: &str| Named {
        place: place.to_owned(),
        skill: skill.to_owned(),
    };
    let got = named_problems(
        &marks(),
        &[
            named("a prompt", "rust-review"),
            named("a prompt", "refactoring"),
            named("an agent", "rust-web"),
            named("a string", "gone"),
        ],
    );
    assert_eq!(
        got,
        [
            (
                "an agent".to_owned(),
                "names the skill `rust-web`, which only the developer delivery carries — a skill the review loads by name is marked review or both in skills/deliveries.json".to_owned()
            ),
            (
                "a string".to_owned(),
                "names the skill `gone`, which no delivery marks — a skill the review loads by name is marked review or both in skills/deliveries.json".to_owned()
            ),
        ]
    );
}

#[test]
fn a_string_names_a_skill_by_its_path_or_as_the_prompts_read_prose() {
    assert_eq!(
        paths_in("`${R}/skills/nix-review/SKILL.md`, skills/review-rules and skills/nix-review"),
        ["nix-review", "review-rules"]
    );
    assert!(paths_in("skills/{name}/SKILL.md, skills/<name>, `skills/`").is_empty());
    let all = skills(&["rust-review", "memory"]);
    assert_eq!(
        named_in_string(
            "load the rust-review skill; the owning skill; skills/memory",
            &all
        ),
        ["memory", "rust-review"]
    );
    assert!(named_in_string("Craft's owning skill", &all).is_empty());
}

#[test]
fn a_string_names_a_skill_as_an_agent_body_does_by_its_prefix_or_backticked_in_any_case() {
    let all = skills(&["rust-web", "rust-ml", "memory", "specs"]);
    assert_eq!(
        named_in_string("load the craft:rust-web skill with the Skill tool", &all),
        ["rust-web"]
    );
    assert_eq!(
        named_in_string("load the `rust-ml` skill", &all),
        ["rust-ml"]
    );
    assert_eq!(
        named_in_string("then the craft-review:memory one", &all),
        ["memory"]
    );
    assert_eq!(named_in_string("Craft's Memory Skill", &all), ["memory"]);
    assert_eq!(
        named_in_string("the domain skills (`specs`)", &all),
        ["specs"]
    );
    assert_eq!(named_in_string("`see \\`specs\\` first`", &all), ["specs"]);
    assert!(named_in_string("the craft:rust-webs skill", &all).is_empty());
}

#[test]
fn skill_body_scanning_covers_review_and_persistent_both_and_skips_deferred_rust_topics_and_developer()
 {
    let (m, form) = read_marks(
        r#"{"review": ["rust-review"], "both": ["refactoring", "rust-errors", "rust-navigation"], "developer": ["rust-web"]}"#,
    );
    assert!(form.is_empty(), "{form:?}");
    assert!(should_scan_skill("rust-review", &m));
    assert!(should_scan_skill("refactoring", &m));
    assert!(should_scan_skill("rust-navigation", &m));
    assert!(!should_scan_skill("rust-errors", &m));
    assert!(!should_scan_skill("rust-web", &m));
    assert!(!should_scan_skill("unmarked", &m));
}

#[test]
fn host_wrapper_self_paths_are_ignored_unless_the_name_is_a_shared_skill() {
    let all = skills(&["craft", "memory", "rust-web"]);
    let wrappers = skills(&["craft", "craft-review", "rust-web"]);
    let text = "Read `$root/skills/craft-review/SKILL.md`, `skills/craft/SKILL.md`, `skills/memory/SKILL.md`, `skills/rust-web/SKILL.md`, `skills/missing/SKILL.md`.";
    assert_eq!(
        named_in_host_skill(text, &all, &wrappers),
        ["craft", "memory", "rust-web", "missing"]
    );
}
