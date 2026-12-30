use std::path::Path;

use super::super::named::named_in_js;
use super::{ROOTS, Script, scripts};
use crate::scratch::{dir, put};

fn test_skills() -> Vec<String> {
    ["memory", "nixos", "rust-ownership", "rust-web"]
        .into_iter()
        .map(str::to_owned)
        .collect()
}

fn files(root: &Path) -> Vec<String> {
    scripts(root, &test_skills())
        .unwrap()
        .into_iter()
        .map(|Script { file, .. }| file)
        .collect()
}

/// One shipped script naming a skill under each root.
fn checkout() -> tempfile::TempDir {
    let d = dir();
    for host in ROOTS {
        put(d.path(), &format!("{host}/a.ts"), "// the memory skill\n");
    }
    d
}

#[test]
fn a_shipped_script_is_read_and_a_test_a_fixture_a_config_a_package_or_a_link_is_not() {
    let d = checkout();
    let p = d.path();
    let skill = "const s = 'the rust-web Skill';\n";
    put(p, "integrations/shared/deep/b.mjs", skill);
    put(p, "integrations/shared/no-name.mjs", "const s = 'x';\n");
    put(
        p,
        "integrations/shared/prefixed.mjs",
        "const s = 'craft-developer:x';\n",
    );
    put(p, "integrations/shared/quoted.ts", "const s = '`x`';\n");
    put(
        p,
        "integrations/shared/bare-slug.mjs",
        "const s = 'rust-ownership';\n",
    );
    put(p, "integrations/shared/hook.sh", "# the rust-web skill\n");
    put(p, "integrations/shared/b.test.mjs", skill);
    put(p, "integrations/shared/fixtures/c.mjs", skill);
    put(p, "integrations/shared/config/d.mjs", skill);
    put(p, "integrations/shared/notes.md", skill);
    put(
        p,
        "integrations/opencode/plugin/node_modules/e/index.js",
        skill,
    );
    put(p, "integrations/claude-code/workflows/review.js", skill);
    std::os::unix::fs::symlink(
        p.join("integrations/shared"),
        p.join("integrations/claude-code/src/shared"),
    )
    .unwrap();
    assert_eq!(
        files(p),
        [
            "integrations/claude-code/src/a.ts",
            "integrations/opencode/plugin/a.ts",
            "integrations/pi/a.ts",
            "integrations/shared/a.ts",
            "integrations/shared/bare-slug.mjs",
            "integrations/shared/deep/b.mjs",
            "integrations/shared/hook.sh",
            "integrations/shared/prefixed.mjs",
            "integrations/shared/quoted.ts",
        ]
    );
}

#[test]
fn a_root_with_no_script_or_none_at_all_is_a_misconfiguration_not_a_pass() {
    let d = checkout();
    let p = d.path();
    std::fs::remove_file(p.join("integrations/pi/a.ts")).unwrap();
    put(p, "integrations/pi/README.md", "the memory skill\n");
    assert_eq!(
        scripts(p, &[]).unwrap_err(),
        "integrations/pi/: no scripts found — nothing was checked (this is a misconfiguration, not a pass)"
    );
    std::fs::remove_dir_all(p.join("integrations/pi")).unwrap();
    assert!(
        scripts(p, &[])
            .unwrap_err()
            .starts_with("integrations/pi/: cannot be read: ")
    );
}

#[test]
fn this_checkout_s_host_scripts_name_the_review_s_skills_and_no_built_engine_is_read() {
    let root = crate::root();
    let skills = ["review-init", "addressing-findings"].map(str::to_owned);
    let found = scripts(&root, &skills).unwrap();
    let named = |file: &str| -> Vec<String> {
        found
            .iter()
            .filter(|s| s.file == file)
            .flat_map(|s| named_in_js(&s.text, &skills))
            .collect()
    };
    assert_eq!(
        named("integrations/opencode/plugin/tools.ts"),
        ["review-init"]
    );
    assert_eq!(
        named("integrations/claude-code/src/triage-findings.js"),
        ["addressing-findings"]
    );
    assert_eq!(
        named("integrations/shared/cli-review-verdict.mjs"),
        ["addressing-findings"]
    );
    assert!(found.iter().all(
        |s| !s.file.starts_with("integrations/claude-code/workflows/")
            && !s.file.contains(".test.")
    ),);
}
