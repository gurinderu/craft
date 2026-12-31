//! The delivery marks over a copy of this checkout: each defect planted is refused at its place, naming the skill.
#![cfg(unix)]

use std::fs;
use std::path::Path;

use super::super::super::run;
use super::{SHIPPED, append, copy_of};
use crate::cli::FAILED;
use crate::scratch::{put, run as check};

const MARKS: &str = "skills/deliveries.json";
const UNSHIPPED: &str = "is written under a plugin this checkout does not ship — integrations/claude-code/.claude-plugin/plugin.json names `craft`";

/// The marks file with `edit` applied to its text.
fn edit_marks(root: &Path, edit: impl Fn(String) -> String) {
    let text = fs::read_to_string(root.join(MARKS)).unwrap();
    put(root, MARKS, &edit(text));
}

/// What the check says of a source of texts it read no reference in.
fn unread(source: &str) -> String {
    format!(
        "FAIL  {source} :: no reference under `craft:`, `craft-review:`, `craft-developer:` read — nothing was checked (this is a misconfiguration, not a pass)"
    )
}

/// The check's problem lines, sorted.
fn problems(root: &Path) -> Vec<String> {
    let r = check(run, root, &[]);
    assert_eq!(r.code, FAILED, "{}", r.out);
    let mut got: Vec<String> = r.err.lines().map(str::to_owned).collect();
    got.sort_unstable();
    got
}

#[test]
fn a_skill_unmarked_marked_twice_or_marked_without_its_directory_is_refused() {
    let root = copy_of(&SHIPPED);
    let p = root.path();
    edit_marks(p, |t| {
        t.replacen("    \"specs\"\n", "    \"zzz\"\n", 1).replacen(
            "\"debugging\",",
            "\"debugging\",\n    \"debugging\",",
            1,
        )
    });
    assert_eq!(
        problems(p),
        [
            "FAIL  skills/deliveries.json :: `zzz` is marked, but skills/zzz holds no SKILL.md",
            "FAIL  skills/deliveries.json :: skill `debugging` is marked 2 times (developer, developer) — each skill is marked once",
            "FAIL  skills/deliveries.json :: skill `specs` carries no delivery mark — list it under review, both or developer",
        ]
    );
}

#[test]
fn a_group_written_twice_or_the_entry_skill_marked_developer_is_refused() {
    let root = copy_of(&SHIPPED);
    let p = root.path();
    edit_marks(p, |t| {
        t.replacen("    \"craft\",\n", "", 1)
            .replacen("\"debugging\",", "\"craft\",\n    \"debugging\",", 1)
            .replacen("  \"both\":", "  \"both\": [],\n  \"both\":", 1)
    });
    let got = problems(p);
    for want in [
        "FAIL  skills/deliveries.json :: group `both` is written 2 times — each group is written once",
        "FAIL  skills/deliveries.json :: the entry skill `craft` is marked developer — it goes with the review plugin alone, so it is marked review",
    ] {
        assert!(got.iter().any(|line| line == want), "{want}: {got:#?}");
    }
}

#[test]
fn a_skill_a_prompt_a_profile_or_an_agent_loads_marked_developer_only_is_refused_naming_it() {
    let root = copy_of(&SHIPPED);
    let p = root.path();
    // The audit's architecture dimension loads the refactoring skill by name; the Rust profile's navigation skill is
    // rust-navigation, which the rust-reviewer agent names too.
    edit_marks(p, |t| {
        t.replacen("[\"refactoring\", \"rust-navigation\"]", "[]", 1)
            .replacen("\"nixos\",", "\"nixos\",\n    \"refactoring\",", 1)
            .replacen("\"rust-ml\",", "\"rust-ml\",\n    \"rust-navigation\",", 1)
    });
    let tail = "which only the developer delivery carries — a skill the review loads by name is marked review or both in skills/deliveries.json";
    assert_eq!(
        problems(p),
        [
            format!(
                "FAIL  cli/crates/craft-review/src/prompts/lens.rs (the binary's non-test code) :: names the skill `rust-navigation`, {tail}"
            ),
            format!(
                "FAIL  cli/crates/craft-review/src/rubric_inline.rs (the binary's non-test code) :: names the skill `rust-navigation`, {tail}"
            ),
            format!(
                "FAIL  content/prompts/audit-dimension-architecture.md :: names the skill `refactoring`, {tail}"
            ),
            format!(
                "FAIL  content/prompts/audit-dimension-dead-code.md :: names the skill `refactoring`, {tail}"
            ),
            format!(
                "FAIL  content/prompts/audit-dimension-duplication.md :: names the skill `refactoring`, {tail}"
            ),
            format!(
                "FAIL  content/prompts/lens-briefs/general-maintainability.md :: names the skill `refactoring`, {tail}"
            ),
            format!(
                "FAIL  content/prompts/triage-validate.md :: names the skill `refactoring`, {tail}"
            ),
            format!(
                "FAIL  integrations/claude-code/agents/rust-reviewer.md :: names the skill `rust-navigation`, {tail}"
            ),
            format!("FAIL  skills/rust-review/SKILL.md :: names the skill `refactoring`, {tail}"),
            format!(
                "FAIL  skills/rust-review/SKILL.md :: names the skill `rust-navigation`, {tail}"
            ),
            format!("FAIL  skills/rust-review/rules.md :: names the skill `refactoring`, {tail}"),
            format!(
                "FAIL  the review's prompts and profiles (craft_review::prompts::skills::named_skills) :: names the skill `refactoring`, {tail}"
            ),
            format!(
                "FAIL  the review's prompts and profiles (craft_review::prompts::skills::named_skills) :: names the skill `rust-navigation`, {tail}"
            ),
        ]
    );
}

#[test]
fn a_topic_rubric_file_gone_is_refused_wherever_the_review_sends_a_reader_to_it() {
    let root = copy_of(&SHIPPED);
    let p = root.path();
    fs::remove_file(p.join("skills/rust-review/unsafe.md")).unwrap();
    let got = problems(p);
    for place in [
        "content/prompts/lens-briefs/rust-safety.md",
        "content/prompts/audit-dimension-rust-miri.md",
        "content/prompts/triage-validate.md",
        "integrations/claude-code/agents/rust-miri.md",
        "integrations/opencode/agents/rust-miri.md",
        "skills/addressing-findings/rust.md",
        "skills/rust-review/rules.md",
    ] {
        let want = format!(
            "FAIL  {place} :: names the rubric file `rust-review/unsafe.md`, which skills/rust-review/unsafe.md does not hold"
        );
        assert!(got.contains(&want), "{want}: {got:#?}");
    }
}

#[test]
fn a_file_an_agent_body_names_bare_beside_its_skill_gone_is_refused_in_that_body() {
    for (file, agent) in [
        (
            "testing.md",
            "integrations/opencode/agents/rust-reviewer.md",
        ),
        (
            "api-design.md",
            "integrations/claude-code/agents/rust-reviewer.md",
        ),
        // Another skill the body names, `review-rules`, holds a file of this name.
        (
            "fp-rules.md",
            "integrations/claude-code/agents/rust-reviewer.md",
        ),
    ] {
        let root = copy_of(&SHIPPED);
        let p = root.path();
        let body = fs::read_to_string(p.join(agent)).unwrap();
        assert!(
            body.contains(&format!("`{file}`")) && !body.contains(&format!("rust-review/{file}")),
            "premise: {agent} names {file} only bare"
        );
        fs::remove_file(p.join("skills/rust-review").join(file)).unwrap();
        let got: Vec<String> = problems(p)
            .into_iter()
            .filter(|l| l.contains(agent))
            .collect();
        assert_eq!(
            got,
            [format!(
                "FAIL  {agent} :: names the file `{file}` of the `rust-review` skill, which skills/rust-review/{file} does not hold"
            )]
        );
    }
}

#[test]
fn a_rubric_file_gone_named_by_a_string_of_the_binary_or_a_host_script_is_refused_and_test_code_is_not()
 {
    let root = copy_of(&SHIPPED);
    let p = root.path();
    // A one-word skill's file, with no backtick, no "skill" and no prefix: read for its path alone.
    let binary = "cli/crates/craft-review/src/planted.rs";
    put(
        p,
        binary,
        "pub const GONE: &str = \"see memory/gone.md\";\npub const HELD: &str = \"see memory/backends.md\";\n#[cfg(test)]\nconst IN_TEST: &str = \"rust-review/gone.md\";\n",
    );
    let host = "integrations/pi/planted.mjs";
    put(
        p,
        host,
        "export const GONE = 'first\\nrust-review/gone.md';\nexport const ONE = 'memory/gone.md';\nexport const HELD = 'rust-review/unsafe.md';\n",
    );
    put(
        p,
        "integrations/pi/planted.test.mjs",
        "const s = 'rust-review/gone.md';\n",
    );
    let gone = |place: &str, f: &str| {
        format!("FAIL  {place} :: names the rubric file `{f}`, which skills/{f} does not hold")
    };
    assert_eq!(
        problems(p),
        [
            gone(
                &format!("{binary} (the binary's non-test code)"),
                "memory/gone.md"
            ),
            gone(&format!("{host} (shipped host code)"), "memory/gone.md"),
            gone(
                &format!("{host} (shipped host code)"),
                "rust-review/gone.md"
            ),
        ]
    );
}

#[test]
fn a_prompt_naming_a_skill_no_delivery_marks_is_refused_at_its_file() {
    let root = copy_of(&SHIPPED);
    let p = root.path();
    append(
        p,
        "content/prompts/lens-briefs/rust-safety.md",
        "\nLoad the owning skill.\n",
    );
    assert_eq!(
        problems(p),
        [
            "FAIL  content/prompts/lens-briefs/rust-safety.md :: names the skill `owning`, which no delivery marks — a skill the review loads by name is marked review or both in skills/deliveries.json"
        ]
    );
}

#[test]
fn an_agent_body_or_a_string_of_the_binary_naming_a_developer_skill_is_refused_and_test_code_is_not()
 {
    let root = copy_of(&SHIPPED);
    let p = root.path();
    append(
        p,
        "integrations/claude-code/agents/rust-miri.md",
        "\nSee `${CLAUDE_PLUGIN_ROOT}/skills/rust-web/SKILL.md`.\n",
    );
    append(
        p,
        "integrations/opencode/agents/memory-recall.md",
        "\nLoad the `debugging` skill.\n",
    );
    let lib = "cli/crates/craft-review/src/lib.rs";
    append(
        p,
        lib,
        "\npub const PLANTED: &str = \"skills/rust-ml/SKILL.md\";\n#[cfg(test)]\nconst IN_TEST: &str = \"skills/rust-cli\";\n",
    );
    let tail = "which only the developer delivery carries — a skill the review loads by name is marked review or both in skills/deliveries.json";
    assert_eq!(
        problems(p),
        [
            format!(
                "FAIL  cli/crates/craft-review/src/lib.rs (the binary's non-test code) :: names the skill `rust-ml`, {tail}"
            ),
            format!(
                "FAIL  integrations/claude-code/agents/rust-miri.md :: names the skill `rust-web`, {tail}"
            ),
            format!(
                "FAIL  integrations/opencode/agents/memory-recall.md :: names the skill `debugging`, {tail}"
            ),
        ]
    );
}

#[test]
fn a_string_of_the_binary_naming_a_developer_skill_by_its_prefix_or_backticked_is_refused_at_its_file()
 {
    let root = copy_of(&SHIPPED);
    let p = root.path();
    let text = "cli/bin/craft/src/hook/role/text.rs";
    append(
        p,
        text,
        "\npub const WEB: &str = \"load the craft:rust-web skill with the Skill tool\";\npub const ML: &str = \"load the `rust-ml` skill\";\npub const SPECS: &str = \"see `specs`\";\n",
    );
    // A file holding no "skill" at all, read for its prefix alone.
    let plain = "cli/crates/craft-review/src/planted.rs";
    put(
        p,
        plain,
        "pub const CLI: &str = \"then craft-developer:rust-cli\";\n",
    );
    let tail = "which only the developer delivery carries — a skill the review loads by name is marked review or both in skills/deliveries.json";
    assert_eq!(
        problems(p),
        [
            format!(
                "FAIL  {text} (the binary's non-test code) :: names the skill `rust-ml`, {tail}"
            ),
            format!(
                "FAIL  {text} (the binary's non-test code) :: names the skill `rust-web`, {tail}"
            ),
            format!("FAIL  {text} (the binary's non-test code) :: names the skill `specs`, {tail}"),
            format!(
                "FAIL  {plain} (the binary's non-test code) :: craft-developer:rust-cli {UNSHIPPED}"
            ),
            format!(
                "FAIL  {plain} (the binary's non-test code) :: names the skill `rust-cli`, {tail}"
            ),
        ]
    );
}

#[test]
fn a_host_script_naming_a_developer_skill_is_refused_and_a_test_or_a_built_engine_is_not() {
    let root = copy_of(&SHIPPED);
    let p = root.path();
    let tools = "integrations/opencode/plugin/tools.ts";
    append(
        p,
        tools,
        "\nexport const PLANTED = 'set it up with the craft:rust-web skill';\n",
    );
    put(
        p,
        "integrations/pi/planted.mjs",
        "export const P = 'then craft-review:debugging';\nexport const Q = `see \\`nixos\\` first`;\n",
    );
    append(
        p,
        "integrations/claude-code/workflows/review.js",
        "\nconst PLANTED = 'the rust-cli skill';\n",
    );
    put(
        p,
        "integrations/shared/planted.test.mjs",
        "const s = 'the rust-cli skill';\n",
    );
    let tail = "which only the developer delivery carries — a skill the review loads by name is marked review or both in skills/deliveries.json";
    assert_eq!(
        problems(p),
        [
            format!("FAIL  {tools} (shipped host code) :: names the skill `rust-web`, {tail}"),
            format!(
                "FAIL  integrations/pi/planted.mjs (shipped host code) :: craft-review:debugging {UNSHIPPED}"
            ),
            format!(
                "FAIL  integrations/pi/planted.mjs (shipped host code) :: names the skill `debugging`, {tail}"
            ),
            format!(
                "FAIL  integrations/pi/planted.mjs (shipped host code) :: names the skill `nixos`, {tail}"
            ),
        ]
    );
}

#[test]
fn a_marks_file_that_is_gone_is_refused() {
    let root = copy_of(&SHIPPED);
    fs::remove_file(root.path().join(MARKS)).unwrap();
    let got = problems(root.path());
    assert_eq!(got.len(), 4, "{got:?}");
    assert!(
        got[2].starts_with("FAIL  skills/deliveries.json :: cannot be read: "),
        "{got:?}"
    );
    // The texts read with the marks were not read.
    assert_eq!(got[0], unread("content/prompts/"));
    assert_eq!(got[1], unread("shipped host code"));
    assert_eq!(got[3], unread("the binary's non-test code"));
}

#[test]
fn a_source_of_names_that_is_gone_or_holds_nothing_is_a_misconfiguration_not_a_pass() {
    let root = copy_of(&SHIPPED);
    let p = root.path();
    fs::remove_dir_all(p.join("content/prompts")).unwrap();
    let agents = p.join("integrations/opencode/agents");
    fs::remove_dir_all(&agents).unwrap();
    fs::create_dir_all(&agents).unwrap();
    let docs = [
        "integrations/agy/README.md",
        "integrations/opencode/install.sh",
        "integrations/pi/README.md",
    ];
    for doc in docs {
        fs::remove_file(p.join(doc)).unwrap();
    }
    let mut got = problems(p);
    for doc in docs {
        let gone = format!("FAIL  {doc} :: cannot be read: ");
        assert_eq!(
            got.extract_if(.., |l| l.starts_with(&gone)).count(),
            1,
            "{doc}"
        );
    }
    assert_eq!(got.len(), 3, "{got:?}");
    assert!(
        got[0].starts_with("FAIL  content/prompts/ :: cannot be read: "),
        "{got:?}"
    );
    assert_eq!(got[1], unread("content/prompts/"));
    assert_eq!(
        got[2],
        "FAIL  integrations/opencode/agents/ :: no files found — nothing was checked (this is a misconfiguration, not a pass)"
    );
}

#[test]
fn a_host_root_that_is_gone_or_holds_no_script_is_a_misconfiguration_not_a_pass() {
    let root = copy_of(&SHIPPED);
    let p = root.path();
    let shared = p.join("integrations/shared");
    fs::remove_dir_all(&shared).unwrap();
    put(p, "integrations/shared/README.md", "the memory skill\n");
    assert_eq!(
        problems(p),
        [
            "FAIL  shipped host code :: integrations/shared/: no scripts found — nothing was checked (this is a misconfiguration, not a pass)".to_owned(),
            unread("shipped host code"),
        ]
    );
    fs::remove_dir_all(&shared).unwrap();
    let got = problems(p);
    assert_eq!(got.len(), 2, "{got:?}");
    assert!(
        got[0].starts_with("FAIL  shipped host code :: integrations/shared/: cannot be read: "),
        "{got:?}"
    );
}

#[test]
fn escaped_and_multiline_binary_strings_naming_developer_skills_are_refused() {
    let root = copy_of(&SHIPPED);
    let p = root.path();
    // Separate file whose raw source triggers neither `may_name` nor `bare_slugs`, so any
    // raw-source pre-filter before parsing and unescaping misses it.
    let escaped_only = "cli/crates/craft-review/src/escaped_only_planted.rs";
    let escaped_src = "pub const B: &str = \"see \\x60specs\\x60\";\n";
    assert!(!crate::skills::access::may_name(escaped_src));
    put(p, escaped_only, escaped_src);
    let unicode_file = "cli/crates/craft-review/src/unicode_planted.rs";
    let unicode_src = "pub const C: &str = \"see \\u{00_60}rust-web\\u{00_60}\";\n";
    assert!(!crate::skills::access::may_name(unicode_src));
    put(p, unicode_file, unicode_src);
    let multiline_raw = "cli/crates/craft-review/src/multiline_raw_planted.rs";
    put(
        p,
        multiline_raw,
        concat!(
            "pub const A: &str = \"load the rust-ml \\\n    skill\";\n",
            "pub const D: &str = r#\"skills/rust-cli/SKILL.md\\n\"#;\n",
        ),
    );
    let tail = "which only the developer delivery carries — a skill the review loads by name is marked review or both in skills/deliveries.json";
    assert_eq!(
        problems(p),
        [
            format!(
                "FAIL  {escaped_only} (the binary's non-test code) :: names the skill `specs`, {tail}"
            ),
            format!(
                "FAIL  {multiline_raw} (the binary's non-test code) :: names the skill `rust-cli`, {tail}"
            ),
            format!(
                "FAIL  {multiline_raw} (the binary's non-test code) :: names the skill `rust-ml`, {tail}"
            ),
            format!(
                "FAIL  {unicode_file} (the binary's non-test code) :: names the skill `rust-web`, {tail}"
            ),
        ]
    );
}

#[test]
fn missing_agy_files_and_empty_host_command_or_skill_dirs_are_refused() {
    let root = copy_of(&SHIPPED);
    let p = root.path();
    fs::remove_file(p.join("integrations/agy/launch.md")).unwrap();
    fs::remove_file(p.join("integrations/agy/package.sh")).unwrap();
    fs::remove_file(p.join("integrations/agy/run.sh")).unwrap();
    let cmds = p.join("integrations/opencode/commands");
    fs::remove_dir_all(&cmds).unwrap();
    fs::create_dir_all(&cmds).unwrap();
    fs::remove_dir_all(p.join("integrations/agy/skills")).unwrap();
    let pi_skills = p.join("integrations/pi/skills");
    fs::remove_dir_all(&pi_skills).unwrap();
    fs::create_dir_all(&pi_skills).unwrap();
    let got = problems(p);
    assert!(
        got.iter()
            .any(|l| l.starts_with("FAIL  integrations/agy/launch.md :: cannot be read: ")),
        "{got:?}"
    );
    assert!(
        got.iter()
            .any(|l| l.starts_with("FAIL  integrations/agy/package.sh :: cannot be read: ")),
        "{got:?}"
    );
    assert!(
        got.iter()
            .any(|l| l.starts_with("FAIL  integrations/agy/run.sh :: cannot be read: ")),
        "{got:?}"
    );
    assert!(
        got.iter()
            .any(|l| l.starts_with("FAIL  integrations/agy/skills/ :: cannot be read: ")),
        "{got:?}"
    );
    assert!(
        got.iter().any(|l| {
            l == "FAIL  integrations/opencode/commands/ :: no files found — nothing was checked (this is a misconfiguration, not a pass)"
        }),
        "{got:?}"
    );
    assert!(
        got.iter().any(|l| {
            l == "FAIL  integrations/pi/skills/ :: no files found — nothing was checked (this is a misconfiguration, not a pass)"
        }),
        "{got:?}"
    );
}

#[test]
fn host_wrapper_filtering_and_per_host_scoping_reject_non_wrappers_and_cross_host_wrappers() {
    let root = copy_of(&SHIPPED);
    let p = root.path();
    // Wrapper unique to agy: referencing it inside agy is allowed, inside pi is refused.
    put(
        p,
        "integrations/agy/skills/only-in-agy/SKILL.md",
        "Agy wrapper.\n",
    );
    append(
        p,
        "integrations/agy/skills/craft-review/SKILL.md",
        "\nSee `$root/skills/only-in-agy/SKILL.md`.\n",
    );
    append(
        p,
        "integrations/pi/skills/craft/SKILL.md",
        "\nSee `$root/skills/only-in-agy/SKILL.md`.\n",
    );
    // Non-wrapper directory (no SKILL.md) under agy: referencing it is refused even inside agy.
    put(
        p,
        "integrations/agy/skills/not-a-wrapper/notes.md",
        "Just notes.\n",
    );
    append(
        p,
        "integrations/agy/skills/craft-review/SKILL.md",
        "\nSee `$root/skills/not-a-wrapper/notes.md`.\n",
    );
    let tail = "which no delivery marks — a skill the review loads by name is marked review or both in skills/deliveries.json";
    assert_eq!(
        problems(p),
        [
            format!(
                "FAIL  integrations/agy/skills/craft-review/SKILL.md :: names the skill `not-a-wrapper`, {tail}"
            ),
            format!(
                "FAIL  integrations/pi/skills/craft/SKILL.md :: names the skill `only-in-agy`, {tail}"
            ),
        ]
    );
}

#[test]
fn bare_developer_slugs_in_prompts_and_relative_cross_skill_links_and_nested_commands_are_refused()
{
    let root = copy_of(&SHIPPED);
    let p = root.path();
    // Bare hyphenated slug, slash/comma lists (including sentence-ending `.`, line-wrap,
    // backtick+bare mix, `or` conjunction), and a labeled single-word slug in a prompt:
    append(
        p,
        "content/prompts/triage-validate.md",
        "\nUse rust-ownership, `nix-review`, or\nnixos., Nix: nix-packaging / nix-flakes; Nix: nix-dev-env; Extra: debugging; Fix: specs.\n",
    );
    // Bare developer slugs in binary non-test code, shipped host scripts (including quoted
    // unpunctuated labeled single-word entries), and shipped agent bodies (none containing
    // `skill`, backticks, or `<plugin>:`):
    let binary_bare = "cli/crates/craft-review/src/bare_slug_planted.rs";
    let binary_src =
        "pub const A: &str = \"rust-fintech\";\npub const B: &str = \"Nix: nixos.\";\n";
    assert!(!crate::skills::access::may_name(binary_src));
    put(p, binary_bare, binary_src);
    let host_bare = "integrations/pi/bare_slug_planted.mjs";
    let host_src = concat!(
        "export const A = 'codebase-onboarding';\n",
        "export const B = 'nix-review, specs.';\n",
        "export const C = { Nix: 'nixos' };\n",
    );
    assert!(!crate::skills::access::may_name(host_src));
    put(p, host_bare, host_src);
    // Separate host script whose only skill reference requires JS delimiter unescaping so
    // `may_reference_js` filtering in `host::scripts` is pinned independently.
    let host_escaped = "integrations/pi/escaped_js_planted.mjs";
    let host_escaped_src = "export const D = \"fix_pointer = debugging\\nNext\";\n";
    assert!(!crate::skills::access::may_name(host_escaped_src));
    put(p, host_escaped, host_escaped_src);
    append(
        p,
        "integrations/claude-code/agents/rust-miri.md",
        "\nSee rust-ownership and Nix: nixos.\n",
    );
    // Relative cross-skill Markdown links from a review skill (top-level and nested subdirectory):
    append(
        p,
        "skills/nix-review/SKILL.md",
        "\nSee [guide](../rust-web/SKILL.md).\n",
    );
    put(
        p,
        "skills/nix-review/sub/guide.md",
        "See [os](../../nixos/SKILL.md) and [deep](../../rust-ml/SKILL.md#sec).\n",
    );
    // Nested OpenCode command file (recursive md_files scan):
    put(
        p,
        "integrations/opencode/commands/nested/deep.md",
        "See `rust-cli`.\n",
    );
    let tail = "which only the developer delivery carries — a skill the review loads by name is marked review or both in skills/deliveries.json";
    assert_eq!(
        problems(p),
        [
            format!(
                "FAIL  {binary_bare} (the binary's non-test code) :: names the skill `nixos`, {tail}"
            ),
            format!(
                "FAIL  {binary_bare} (the binary's non-test code) :: names the skill `rust-fintech`, {tail}"
            ),
            format!(
                "FAIL  content/prompts/triage-validate.md :: names the skill `debugging`, {tail}"
            ),
            format!(
                "FAIL  content/prompts/triage-validate.md :: names the skill `nix-dev-env`, {tail}"
            ),
            format!(
                "FAIL  content/prompts/triage-validate.md :: names the skill `nix-flakes`, {tail}"
            ),
            format!(
                "FAIL  content/prompts/triage-validate.md :: names the skill `nix-packaging`, {tail}"
            ),
            format!("FAIL  content/prompts/triage-validate.md :: names the skill `nixos`, {tail}"),
            format!(
                "FAIL  content/prompts/triage-validate.md :: names the skill `rust-ownership`, {tail}"
            ),
            format!("FAIL  content/prompts/triage-validate.md :: names the skill `specs`, {tail}"),
            format!(
                "FAIL  integrations/claude-code/agents/rust-miri.md :: names the skill `nixos`, {tail}"
            ),
            format!(
                "FAIL  integrations/claude-code/agents/rust-miri.md :: names the skill `rust-ownership`, {tail}"
            ),
            format!(
                "FAIL  integrations/opencode/commands/nested/deep.md :: names the skill `rust-cli`, {tail}"
            ),
            format!(
                "FAIL  {host_bare} (shipped host code) :: names the skill `codebase-onboarding`, {tail}"
            ),
            format!("FAIL  {host_bare} (shipped host code) :: names the skill `nixos`, {tail}"),
            format!("FAIL  {host_bare} (shipped host code) :: names the skill `specs`, {tail}"),
            format!(
                "FAIL  {host_escaped} (shipped host code) :: names the skill `debugging`, {tail}"
            ),
            format!("FAIL  skills/nix-review/SKILL.md :: names the skill `rust-web`, {tail}"),
            format!("FAIL  skills/nix-review/sub/guide.md :: names the skill `nixos`, {tail}"),
            format!("FAIL  skills/nix-review/sub/guide.md :: names the skill `rust-ml`, {tail}"),
        ]
    );
}

#[test]
fn host_commands_agy_host_skills_prompts_and_review_skills_refuse_developer_links() {
    let root = copy_of(&SHIPPED);
    let p = root.path();
    // Newly scanned surfaces with planted developer-skill references:
    append(
        p,
        "integrations/opencode/commands/audit.md",
        "\nSee `rust-web`.\n",
    );
    append(
        p,
        "integrations/agy/launch.md",
        "\nSee `skills/rust-ml/SKILL.md`.\n",
    );
    append(p, "integrations/agy/package.sh", "\n# craft:rust-cli\n");
    append(p, "integrations/agy/run.sh", "\n# the debugging skill\n");
    append(
        p,
        "integrations/agy/skills/craft-review/SKILL.md",
        "\nSee `nixos`.\n",
    );
    append(
        p,
        "integrations/opencode/skills/craft/SKILL.md",
        "\nSee `nix-flakes`.\n",
    );
    append(
        p,
        "integrations/pi/skills/craft/SKILL.md",
        "\nSee `specs`.\n",
    );
    // Prompt template using path/backtick/prefix forms (not only "the <name> skill"):
    append(
        p,
        "content/prompts/lens.md",
        "\nCheck `rust-ownership` and skills/nix-packaging/SKILL.md.\n",
    );
    // Review-marked skill, a topic rubric file of one, and `both` skills:
    append(p, "skills/nix-review/rules.md", "\nSee `nix-dev-env`.\n");
    append(
        p,
        "skills/rust-review/errors.md",
        "\nSee `rust-errors` and [design](../rust-traits/dispatch.md).\n",
    );
    append(p, "skills/refactoring/SKILL.md", "\nSee `rust-fintech`.\n");
    append(
        p,
        "skills/rust-navigation/SKILL.md",
        "\nSee `codebase-onboarding`.\n",
    );
    // Excluded surfaces must NOT trigger failures:
    // - developer-marked skills, a Rust topic's included
    append(p, "skills/debugging/SKILL.md", "\nSee `rust-ownership`.\n");
    append(
        p,
        "skills/rust-errors/SKILL.md",
        "\nSee `rust-ownership`.\n",
    );
    // - review/both references on newly scanned surfaces must pass
    append(
        p,
        "integrations/opencode/commands/craft-review.md",
        "\nSee `rust-review` and `refactoring`.\n",
    );

    let tail = "which only the developer delivery carries — a skill the review loads by name is marked review or both in skills/deliveries.json";
    assert_eq!(
        problems(p),
        [
            format!("FAIL  content/prompts/lens.md :: names the skill `nix-packaging`, {tail}"),
            format!("FAIL  content/prompts/lens.md :: names the skill `rust-ownership`, {tail}"),
            format!("FAIL  integrations/agy/launch.md :: names the skill `rust-ml`, {tail}"),
            format!("FAIL  integrations/agy/package.sh :: names the skill `rust-cli`, {tail}"),
            format!("FAIL  integrations/agy/run.sh :: names the skill `debugging`, {tail}"),
            format!(
                "FAIL  integrations/agy/skills/craft-review/SKILL.md :: names the skill `nixos`, {tail}"
            ),
            format!(
                "FAIL  integrations/opencode/commands/audit.md :: names the skill `rust-web`, {tail}"
            ),
            format!(
                "FAIL  integrations/opencode/skills/craft/SKILL.md :: names the skill `nix-flakes`, {tail}"
            ),
            format!(
                "FAIL  integrations/pi/skills/craft/SKILL.md :: names the skill `specs`, {tail}"
            ),
            format!("FAIL  skills/nix-review/rules.md :: names the skill `nix-dev-env`, {tail}"),
            format!("FAIL  skills/refactoring/SKILL.md :: names the skill `rust-fintech`, {tail}"),
            format!(
                "FAIL  skills/rust-navigation/SKILL.md :: names the skill `codebase-onboarding`, {tail}"
            ),
            format!("FAIL  skills/rust-review/errors.md :: names the skill `rust-errors`, {tail}"),
            format!("FAIL  skills/rust-review/errors.md :: names the skill `rust-traits`, {tail}"),
        ]
    );
}
