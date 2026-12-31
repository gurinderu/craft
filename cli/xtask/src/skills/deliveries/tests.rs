use std::path::Path;

use super::super::refs::Refs;
use super::files::{absent_bare_files, absent_files};
use super::named::{
    bare_slugs, host_wrappers, linked_skills, named_in_agent, named_in_host_skill, named_in_js,
    named_in_string, paths_in, should_scan_skill, unescape_js_delims,
};
use super::{Marks, Named, mark_problems, named_problems, read_marks};
use crate::scratch::put;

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
fn a_group_written_twice_is_refused_and_a_skill_only_the_first_marks_is_seen() {
    let (m, form) = read_marks(
        r#"{"review": ["craft", "specs"], "both": [], "developer": ["specs"], "review": ["craft"]}"#,
    );
    assert_eq!(
        form,
        ["group `review` is written 2 times — each group is written once"]
    );
    assert_eq!(m.get("specs"), Some(&vec!["review", "developer"]));
}

#[test]
fn a_group_written_again_as_no_list_is_refused_as_written_twice() {
    let (m, form) =
        read_marks(r#"{"review": ["craft"], "both": [], "developer": [], "review": "craft"}"#);
    assert_eq!(
        form,
        ["group `review` is written 2 times — each group is written once"]
    );
    assert_eq!(m.get("craft"), Some(&vec!["review"]));
}

#[test]
fn the_entry_skill_marked_anything_but_review_is_refused_by_name() {
    for (group, others) in [
        ("both", r#""review": [], "developer": []"#),
        ("developer", r#""review": [], "both": []"#),
    ] {
        let (m, form) = read_marks(&format!(r#"{{"{group}": ["craft"], {others}}}"#));
        assert!(form.is_empty(), "{form:?}");
        assert_eq!(
            mark_problems(&m, &skills(&["craft"])),
            [format!(
                "the entry skill `craft` is marked {group} — it goes with the review plugin alone, so it is marked review"
            )]
        );
    }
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
    assert_eq!(named_in_js("`see \\`specs\\` first`", &all), ["specs"]);
    assert!(named_in_string("the craft:rust-webs skill", &all).is_empty());
}

#[test]
fn skill_body_scanning_covers_every_review_and_both_skill_and_skips_developer() {
    let (m, form) = read_marks(
        r#"{"review": ["rust-review"], "both": ["refactoring", "rust-navigation"], "developer": ["rust-errors", "rust-web"]}"#,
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
fn a_rubric_file_of_a_skill_named_by_its_path_must_be_there() {
    let root = tempfile::tempdir().unwrap();
    put(root.path(), "skills/rust-review/unsafe.md", "rubric");
    let all = skills(&["rust-review"]);
    let absent = |text: &str| absent_files(text, &all, root.path());
    for held in [
        "Load the rust-review/unsafe.md rubric",
        "`rust-review/unsafe.md`",
        "`${R}/skills/rust-review/unsafe.md`",
        // Not a skill's: another directory's file, a template, a longer path.
        "prompts/rust-review/x.md, other/x.md, `rust-review/<topic>.md`",
    ] {
        assert!(absent(held).is_empty(), "{held}: {:?}", absent(held));
    }
    for gone in [
        "Load the rust-review/gone.md rubric",
        "(→ `rust-review/gone.md`)",
        "rust-review/gone.md",
        "`${R}/skills/rust-review/gone.md`",
    ] {
        assert_eq!(
            absent(gone),
            [
                "names the rubric file `rust-review/gone.md`, which skills/rust-review/gone.md does not hold"
            ],
            "{gone}"
        );
    }
}

/// What [`absent_bare_files`] says of `body` in a checkout of three skills, where `fp-rules.md` is `review-rules`'s
/// alone.
fn bare(body: &str) -> Vec<String> {
    let root = tempfile::tempdir().unwrap();
    for held in [
        "skills/rust-review/rules.md",
        "skills/review-rules/rules.md",
        "skills/review-rules/fp-rules.md",
        "skills/memory/backends.md",
    ] {
        put(root.path(), held, "rubric");
    }
    let all = skills(&["memory", "review-rules", "rust-review"]);
    absent_bare_files(body, &all, root.path())
}

fn gone_from(skill: &str, file: &str) -> String {
    format!(
        "names the file `{file}` of the `{skill}` skill, which skills/{skill}/{file} does not hold"
    )
}

#[test]
fn a_bare_file_is_held_to_the_nearest_skill_named_before_it_in_its_paragraph() {
    for held in [
        "Read `${R}/skills/rust-review/SKILL.md`\nand the files beside it (`rules.md`).",
        "The `rust-review` skill, then the review-rules skill's `rules.md` and `fp-rules.md`.",
        "The `rust-review` skill, then `memory/SKILL.md` and `backends.md`.",
        "The `rust-review` skill, then `memory/backends.md`, again `backends.md`.",
    ] {
        assert_eq!(bare(held), Vec::<String>::new(), "{held}");
    }
    for gone in [
        "Read `${R}/skills/rust-review/SKILL.md`\nand the files beside it (`rules.md`, `fp-rules.md`).\n\nThe root holds `<root>/skills/review-rules`.",
        "The `review-rules` skill, then the `rust-review` skill's `fp-rules.md`, not the `review-rules` skill.",
    ] {
        assert_eq!(
            bare(gone),
            [gone_from("rust-review", "fp-rules.md")],
            "{gone}"
        );
    }
}

#[test]
fn a_bare_file_is_held_to_the_skill_named_for_it_right_after_it() {
    let before = "By the `rust-review` skill. ";
    for held in [
        "`fp-rules.md` in the `review-rules` skill's directory",
        "`fp-rules.md` beside `SKILL.md` in the\n`review-rules` skill's directory",
        "`fp-rules.md` and `rules.md` of the review-rules skill",
        "(`fp-rules.md`) in the `craft-review:review-rules` skill",
        // No skill's name: the nearest one before stands.
        "`rules.md` in the same skill",
    ] {
        let body = format!("{before}{held}");
        assert_eq!(bare(&body), Vec::<String>::new(), "{body}");
    }
    let before = "By the `review-rules` skill. ";
    for (gone, skill) in [
        (
            "`fp-rules.md` in the `rust-review` skill's directory",
            "rust-review",
        ),
        (
            "`fp-rules.md` beside `SKILL.md` in the `rust-review` skill's directory",
            "rust-review",
        ),
        (
            "`fp-rules.md`, `rules.md` in the Rust-Review skill",
            "rust-review",
        ),
        (
            "`fp-rules.md` in the `rust-reviw` skill's directory",
            "rust-reviw",
        ),
    ] {
        let body = format!("{before}{gone}");
        assert_eq!(bare(&body), [gone_from(skill, "fp-rules.md")], "{body}");
    }
}

#[test]
fn a_bare_file_with_no_skill_named_beside_it_is_the_body_s_one_skill_s_or_is_asked_for_by_path() {
    assert_eq!(
        bare("The `review-rules` skill.\n\nRead `fp-rules.md`."),
        Vec::<String>::new()
    );
    assert_eq!(
        bare("The `rust-review` skill.\n\nRead `fp-rules.md`."),
        [gone_from("rust-review", "fp-rules.md")]
    );
    let ask = |file: &str| {
        format!(
            "names the file `{file}` and not which skill's it is — name it by its path (`<skill>/{file}`)"
        )
    };
    // Both skills hold the one, one of them the other: which is meant is told by neither.
    assert_eq!(
        bare(
            "The `rust-review` skill and the `review-rules` skill.\n\nRead `rules.md` and `fp-rules.md`."
        ),
        [ask("fp-rules.md"), ask("rules.md")]
    );
    assert_eq!(bare("Read `rules.md`."), [ask("rules.md")]);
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

#[test]
fn host_wrappers_keeps_only_direct_subdirs_with_skill_md() {
    let files = skills(&[
        "craft-review/SKILL.md",
        "craft-review/extra.md",
        "not-a-wrapper/notes.md",
        "README.md",
        "nested/sub/SKILL.md",
        "craft/SKILL.md",
    ]);
    assert_eq!(host_wrappers(&files), ["craft-review", "craft"]);
}

#[test]
fn bare_slugs_catches_hyphenated_delimited_lists_and_labeled_entries() {
    let all = skills(&[
        "debugging",
        "nix-dev-env",
        "nix-flakes",
        "nix-packaging",
        "nix-review",
        "nixos",
        "rust-errors",
        "rust-ownership",
        "rust-testing",
        "rust-web",
        "specs",
        "sql-review",
    ]);
    for (input, want) in [
        (
            "(Rust: rust-errors/rust-ownership; Nix: nix-packaging/nix-flakes/nixos/nix-dev-env; SQL: sql-review)",
            &[
                "nix-dev-env",
                "nix-flakes",
                "nix-packaging",
                "rust-errors",
                "rust-ownership",
                "sql-review",
                "nixos",
            ][..],
        ),
        ("See rust-ownership.", &["rust-ownership"]),
        ("nix-review/nixos", &["nix-review", "nixos"]),
        ("Use nix-review/nixos.", &["nix-review", "nixos"]),
        ("Use debugging/specs.", &["debugging", "specs"]),
        ("Nix: nix-review / nixos;", &["nix-review", "nixos"]),
        ("Nix: nix-review, nixos.", &["nix-review", "nixos"]),
        ("Nix: nix-review,\tnixos;", &["nix-review", "nixos"]),
        ("(Nix: nix-review,\nnixos)", &["nix-review", "nixos"]),
        ("(Nix: nix-review/\nnixos)", &["nix-review", "nixos"]),
        ("Use debugging,\nspecs.", &["debugging", "specs"]),
        ("(Nix: `nix-review`/nixos)", &["nix-review", "nixos"]),
        ("(Nix: `nix-review`, nixos)", &["nix-review", "nixos"]),
        ("(Nix: nixos/`nix-review`)", &["nix-review", "nixos"]),
        ("(Nix: nixos, `nix-review`)", &["nix-review", "nixos"]),
        ("Use `craft:nix-review`, nixos", &["nix-review", "nixos"]),
        (
            "Use `craft-review:nix-review`/nixos",
            &["nix-review", "nixos"],
        ),
        (
            "Use `craft-developer:nixos`/nix-review",
            &["nix-review", "nixos"],
        ),
        ("(Nix: 'nix-review', 'nixos')", &["nix-review", "nixos"]),
        ("(\"debugging\", \"specs\")", &["debugging", "specs"]),
        ("(Nix: nix-review, or nixos)", &["nix-review", "nixos"]),
        ("(Nix: nix-review or nixos)", &["nix-review", "nixos"]),
        ("Nix: nix-review\nor\nnixos.", &["nix-review", "nixos"]),
        ("Use debugging and specs.", &["debugging", "specs"]),
        ("Use debugging\nand\nspecs.", &["debugging", "specs"]),
        ("Nix: nix-review and/or nixos", &["nix-review", "nixos"]),
        ("Nix: nix-review, and/or nixos", &["nix-review", "nixos"]),
        ("Nix: nix-review OR nixos", &["nix-review", "nixos"]),
        ("Use debugging + specs", &["debugging", "specs"]),
        ("Nix: nix-review + nixos", &["nix-review", "nixos"]),
        ("fix_pointer = nixos + specs", &["nixos", "specs"]),
        ("Nix: nix-review | nixos", &["nix-review", "nixos"]),
        ("(Nix: nix-review, and\nspecs.)", &["nix-review", "specs"]),
        ("rust-testing/debugging", &["rust-testing", "debugging"]),
        ("(Nix: nixos;)", &["nixos"]),
        ("(Nix: nixos ;)", &["nixos"]),
        ("Nix: nixos \n", &["nixos"]),
        ("Nix: nixos.", &["nixos"]),
        ("fix_pointer = nixos + one-line fix", &["nixos"]),
        ("Nix: nixos | other", &["nixos"]),
        ("'Nix: nixos'", &["nixos"]),
        ("Nix: 'nixos'", &["nixos"]),
        ("Nix: `nixos`", &["nixos"]),
        ("fix_pointer = \"specs\"", &["specs"]),
        ("\"fix_pointer\": \"nixos\"", &["nixos"]),
        ("{ Nix: \"nixos\" }", &["nixos"]),
        ("\"fix_pointer = specs\"", &["specs"]),
        ("`Nix: nixos`", &["nixos"]),
        ("[Nix: nixos]", &["nixos"]),
        ("{Nix: nixos}", &["nixos"]),
        ("Nix:\tnixos)", &["nixos"]),
        ("fix_pointer = nixos", &["nixos"]),
        ("fix_pointer = specs.", &["specs"]),
        ("fix_pointer = specs,\n", &["specs"]),
        ("nix-review/nixos.md", &["nix-review"]),
    ] {
        assert_eq!(bare_slugs(input, &all), want, "{input}");
    }
}

#[test]
fn bare_slugs_ignores_prose_extensions_quoted_prose_and_unpaired_or_duplicate_lists() {
    let all = skills(&[
        "debugging",
        "nix-packaging",
        "nix-review",
        "nixos",
        "rust-web",
        "specs",
    ]);
    for clean in [
        "prompts/lens-briefs/nix-packaging.md",
        "Nix: nixos.md",
        "debugging/specs.md",
        "debugging, specs.rs",
        "foo/specs/bar/specs",
        "debugging, debugging",
        "`cli/proofs/src/specs/mod.rs`, `src/debugging/mod.rs`",
        "`cargo test debugging`, specs",
        "'cli/proofs/src/specs/mod.rs', 'src/debugging/mod.rs'",
        "\"cli/proofs/src/specs/mod.rs\", \"src/debugging/mod.rs\"",
        "'debugging\", \"specs'",
        "const msg = \"debugging, step by step\";",
        "{ note: \"specs. See README.\" }",
        "const help = \"debugging\nMore details\";",
        "const s = \"note: 'specs\";",
        "Nix: \"nixos",
        "Nix: 'nixos\"",
        "const raw = \"Nix: nixos\\nNext\";",
        "my-rust-web rust-web-extra rust_web rust-webs xrust-web",
        "NixOS/home-manager NixOS/HM option",
        "testing/debugging root-cause debugging task",
        "gRPC or OpenAPI specs vendored",
        "Note: debugging a flaky test",
        "nixos;",
        "plain nixos mention",
        "debugging, ;",
    ] {
        assert_eq!(bare_slugs(clean, &all), Vec::<String>::new(), "{clean}");
    }
}

#[test]
fn js_delimiter_unescaping_applies_only_to_js_host_scripts_and_preserves_escaped_backslashes() {
    assert_eq!(
        unescape_js_delims(r#"a\nb\rc\td\"e\'f\`g\\nh\zi\"#),
        "a\nb\rc\td\"e'f`g\\nh\\zi\\"
    );
    let all = skills(&["nix-review", "nixos", "specs"]);
    // JS host scripts decode string/template delimiter escapes symmetrically with Rust literals:
    for (input, want) in [
        (
            r"`Use \`nix-review\`, nixos.`",
            &["nix-review", "nixos"][..],
        ),
        (r"`See \`Nix: nixos\``", &["nixos"]),
        (r#""Nix: nixos\nNext line""#, &["nixos"]),
        (r#""Nix: nixos\rNext""#, &["nixos"]),
        (r#""fix_pointer = specs\t""#, &["specs"]),
        (r#""see \"Nix: nixos\"""#, &["nixos"]),
        (r"'see \'Nix: nixos\''", &["nixos"]),
    ] {
        assert_eq!(named_in_js(input, &all), want, "{input}");
    }
    // Decoded/raw Rust strings and Markdown must NOT be JS-unescaped, and JS must decode only once:
    assert_eq!(
        named_in_string(r"Nix: nixos\nNext", &all),
        Vec::<String>::new()
    );
    assert_eq!(named_in_string(r"\`specs\`", &all), Vec::<String>::new());
    assert_eq!(named_in_js(r#""\\`specs\\`""#, &all), Vec::<String>::new());
    // Relative `<skill>/SKILL.md` embeds at start-of-string and mid-string are caught, while
    // non-skill or boundary-violating paths are ignored:
    assert_eq!(named_in_string("nixos/SKILL.md", &all), ["nixos"]);
    assert_eq!(
        named_in_string("other/SKILL.md and nixos/SKILL.md", &all),
        ["nixos"]
    );
    for clean in [
        "my_nixos/SKILL.md",
        "v1.nixos/SKILL.md",
        "Xnixos/SKILL.md",
        "nixos/SKILL.mdx",
    ] {
        assert_eq!(
            named_in_string(clean, &all),
            Vec::<String>::new(),
            "{clean}"
        );
    }
}

#[test]
fn named_in_agent_detects_bare_slugs_case_insensitive_prose_and_paths() {
    let all = skills(&[
        "debugging",
        "nix-review",
        "nixos",
        "rust-ownership",
        "rust-web",
        "specs",
    ]);
    assert_eq!(
        named_in_agent("See rust-ownership and Nix: nix-review, nixos.", &all),
        ["nix-review", "rust-ownership", "nixos"]
    );
    assert_eq!(named_in_agent("Nix: nixos.", &all), ["nixos"]);
    assert_eq!(
        named_in_agent(
            "Load the Debugging skill, see `Specs`, use Craft:nixos.",
            &all
        ),
        ["debugging", "nixos", "specs"]
    );
    // Isolated single-word path and prefix forms (not matched by bare_slugs) pin paths_in & access:
    let path_only = "Read skills/nixos/other.md today.";
    let prefix_only = "Use craft:specs today.";
    assert_eq!(bare_slugs(path_only, &all), Vec::<String>::new());
    assert_eq!(bare_slugs(prefix_only, &all), Vec::<String>::new());
    assert_eq!(named_in_agent(path_only, &all), ["nixos"]);
    assert_eq!(named_in_agent(prefix_only, &all), ["specs"]);
}

#[test]
fn linked_skills_resolves_relative_cross_skill_markdown_links_and_dedups() {
    let refs = Refs::new().unwrap();
    let all = skills(&["nix-review", "nixos", "rust-web"]);
    assert_eq!(
        linked_skills(
            &refs,
            Path::new("skills/nix-review/SKILL.md"),
            "See [guide](../rust-web/SKILL.md), [again](../rust-web/other.md#sec), [os](../nixos/SKILL.md), [readme](../../README.md), [other](../../other/rust-web/SKILL.md), [idx](../README.md), [unk](../unknown/SKILL.md), [url](https://example.com/skills/rust-web/SKILL.md).",
            &all
        ),
        ["nixos", "rust-web"]
    );
    assert_eq!(
        linked_skills(
            &refs,
            Path::new("skills/nix-review/sub/guide.md"),
            "See [deep](../../rust-web/SKILL.md).",
            &all
        ),
        ["rust-web"]
    );
    assert_eq!(
        linked_skills(
            &refs,
            Path::new("integrations/agy/skills/craft-review/SKILL.md"),
            "See [shared](../../../../skills/rust-web/SKILL.md).",
            &all
        ),
        ["rust-web"]
    );
}
