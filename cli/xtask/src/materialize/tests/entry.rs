//! craft's entry skill in each built delivery (realm @nick/craft, node #854): the checkout's `skills/craft/SKILL.md`
//! switches between hosts; each delivery lays its own host's body there, alone, and no other host's names.

use std::fs;
use std::path::Path;

use super::super::claude_code::{ENTRY_BODY, lay as lay_claude_code};
use super::super::opencode::lay as lay_opencode;
use super::repo;
use crate::scratch::{dir, git};

fn checkout() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

/// The names of the files in `dir`, sorted.
fn listed(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// The words that name a host or what only that host has, the laid body of every other host must not hold.
const HOSTS: [(&str, &[&str]); 4] = [
    ("claude-code", &["Claude Code", "Workflow", "Skill tool"]),
    ("codex", &["Codex", "codex"]),
    ("opencode", &["OpenCode", "/craft-review", "install.sh"]),
    (
        "pi",
        &[
            "craft_review",
            "`craft-review` skill",
            " pi ",
            " pi.",
            "package root",
        ],
    ),
];

fn holds_no_other_host(body: &str, host: &str) {
    for (other, words) in HOSTS.iter().filter(|(h, _)| *h != host) {
        for word in *words {
            assert!(
                !body.contains(word),
                "{host}'s body names {other}: {word:?}"
            );
        }
    }
}

#[test]
fn the_claude_code_copy_carries_only_its_own_entry_body_as_skill_md() {
    let r = repo();
    let into = dir();
    let copy = lay_claude_code(r.path(), into.path()).unwrap();
    assert_eq!(listed(&copy.join("skills/craft")), ["SKILL.md"]);
    assert_eq!(
        fs::read_to_string(copy.join("skills/craft/SKILL.md")).unwrap(),
        "claude code body"
    );
}

#[test]
fn a_checkout_without_the_claude_code_entry_body_is_refused() {
    let r = repo();
    let root = r.path();
    git(root, &["rm", "-q", ENTRY_BODY]);
    git(root, &["commit", "-q", "-m", "gone"]);
    let into = dir();
    let err = lay_claude_code(root, into.path()).unwrap_err();
    assert!(err.contains("claude-code.md"), "{err}");
}

#[test]
fn each_built_delivery_of_the_checkout_lays_its_hosts_body_and_no_other_hosts_names() {
    let into = dir();
    let claude = lay_claude_code(checkout(), into.path()).unwrap();
    let opencode = lay_opencode(checkout(), into.path()).unwrap();
    for (copy, host, source) in [
        (&claude, "claude-code", ENTRY_BODY),
        (
            &opencode,
            "opencode",
            "integrations/opencode/skills/craft/SKILL.md",
        ),
    ] {
        assert_eq!(listed(&copy.join("skills/craft")), ["SKILL.md"], "{host}");
        let laid = fs::read_to_string(copy.join("skills/craft/SKILL.md")).unwrap();
        assert_eq!(
            laid,
            fs::read_to_string(checkout().join(source)).unwrap(),
            "{host}"
        );
        holds_no_other_host(&laid, host);
    }
    // pi loads its own skills directory as it stands; Codex reads the checkout's switch and then its own file.
    for (host, file) in [
        ("pi", "integrations/pi/skills/craft/SKILL.md"),
        ("codex", "skills/craft/codex.md"),
    ] {
        holds_no_other_host(&fs::read_to_string(checkout().join(file)).unwrap(), host);
    }
}
