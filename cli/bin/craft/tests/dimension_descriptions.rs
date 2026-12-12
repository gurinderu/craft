//! Every description that lists the audit's dimensions names each one the catalogue holds: the
//! `--no-dimensions` help, `docs/cli.md` and the OpenCode tool. A dimension added to the catalogue
//! fails here until it has its words and every list names it.
#![expect(
    clippy::unwrap_used,
    clippy::string_slice,
    reason = "the fixture helpers fail the test loudly, like the tests they serve; the list is cut at \
              an ASCII full stop"
)]

use std::path::Path;
use std::process::Command;

use craft_audit::dimensions::{GENERAL, RUST};

/// Each dimension by name, with the words a description may name it by.
const WORDS: [(&str, &[&str]); 13] = [
    ("architecture", &["architecture"]),
    ("dead-code", &["dead code"]),
    ("duplication", &["duplication"]),
    ("test-health", &["test health"]),
    ("rust-security", &["security"]),
    ("rust-miri", &["Miri"]),
    ("rust-semver", &["semver"]),
    ("rust-build-matrix", &["build matrix", "build-matrix"]),
    ("rust-deps", &["dependency", "dependencies", "deps"]),
    ("rust-unused-crates", &["unused-crate", "unused crates"]),
    (
        "rust-crate-decomposition",
        &["crate-decomposition", "crate decomposition"],
    ),
    ("rust-tests-cov", &["test-coverage", "test coverage"]),
    (
        "rust-contracts",
        &[
            "inter-crate contract",
            "contracts between the workspace's crates",
        ],
    ),
];

fn flat(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn file(rel: &str) -> String {
    let at = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .join(rel);
    flat(&std::fs::read_to_string(at).unwrap())
}

#[test]
fn the_words_cover_exactly_the_catalogue() {
    let mut named: Vec<&str> = WORDS.iter().map(|(n, _)| *n).collect();
    let mut catalogue: Vec<&str> = GENERAL.iter().chain(RUST.iter()).copied().collect();
    named.sort_unstable();
    catalogue.sort_unstable();
    assert_eq!(named, catalogue);
}

#[test]
fn every_list_of_the_dimensions_names_each_one() {
    let help = Command::new(env!("CARGO_BIN_EXE_craft"))
        .args(["audit", "start", "--help"])
        .output()
        .unwrap();
    assert!(help.status.success(), "{help:?}");
    let help = flat(&String::from_utf8(help.stdout).unwrap());
    let flag = help.split("--no-dimensions").nth(1).unwrap_or_default();
    let docs = file("docs/cli.md");
    let docs = docs.split("**Dimensions:**").nth(1).unwrap_or_default();
    let tool = file("integrations/opencode/plugin/tools.ts");
    let tool = tool.split("`dimensions` (").nth(1).unwrap_or_default();
    for (surface, text) in [
        ("--no-dimensions help", flag),
        ("docs/cli.md", docs),
        ("the OpenCode tool", tool),
    ] {
        // The list alone: up to the end of its sentence.
        let list = &text[..text.find(". ").unwrap_or(text.len())];
        for (name, words) in WORDS {
            assert!(
                words.iter().any(|w| list.contains(w)),
                "{surface} does not name {name}: {list}"
            );
        }
    }
}

/// The audit skill's list of the dimensions names each one the catalogue holds by its own name, in
/// bold, and none it does not.
#[test]
fn the_audit_skill_names_each_dimension_of_the_catalogue() {
    let skill = file("skills/audit/SKILL.md");
    let section = skill
        .split("## The dimensions")
        .nth(1)
        .and_then(|s| s.split("- in any language:").nth(1))
        .and_then(|s| s.split("Each answers with").next())
        .unwrap_or_default();
    let mut named: Vec<&str> = section
        .split("**")
        .skip(1)
        .step_by(2)
        .filter(|w| w.chars().all(|c| c.is_ascii_lowercase() || c == '-'))
        .collect();
    named.sort_unstable();
    named.dedup();
    let mut catalogue: Vec<&str> = GENERAL.iter().chain(RUST.iter()).copied().collect();
    catalogue.sort_unstable();
    assert_eq!(named, catalogue, "{section}");
}
