//! The prefixes of the plugins craft splits into (realm @nick/craft, #924), over a copy of this checkout whose texts
//! are rewritten to them: each wrong reference planted is named, and a prefix the check does not know is no pass.
#![cfg(unix)]

use std::fs;
use std::path::Path;

use tempfile::TempDir;

use super::super::super::exceptions::EXCEPTIONS;
use super::super::super::inventory::{names, plugin_field};
use super::super::super::manifests::MARKETPLACES;
use super::super::super::run;
use super::super::manifests::split;
use super::{SHIPPED, append, copy_of};
use crate::cli::{FAILED, PASSED};
use crate::scratch::{put, run as check};

const AGENTS: &str = "integrations/claude-code/agents";
pub(super) const ENGINES: &str = "integrations/claude-code/src";
pub(super) const MANIFEST: &str = "integrations/claude-code/.claude-plugin/plugin.json";
const PI: &str = "integrations/pi/skills/craft/SKILL.md";
const MISCONFIGURED: &str = "nothing was checked (this is a misconfiguration, not a pass)";

/// Every text at or under `rel`, `from` replaced by `to`.
fn rename(root: &Path, rel: &str, from: &str, to: &str) {
    let path = root.join(rel);
    if path.is_dir() {
        for f in names(&path, "", false).unwrap() {
            rename(root, &format!("{rel}/{f}"), from, to);
        }
    } else if let Ok(text) = fs::read_to_string(&path)
        && text.contains(from)
    {
        put(root, rel, &text.replace(from, to));
    }
}

/// Both plugin manifests of the copy at `p` naming the plugin `name`.
fn name_plugin(p: &Path, name: &str) {
    for rel in [MANIFEST, ".codex-plugin/plugin.json"] {
        let text = fs::read_to_string(p.join(rel)).unwrap();
        let mut manifest: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(manifest["name"], "craft", "premise: {rel} names craft");
        manifest["name"] = name.into();
        put(p, rel, &manifest.to_string());
    }
}

/// A copy of this checkout as the switch leaves it: the manifests name `craft-review`, the marketplaces
/// offer the two plugins beside `craft`, and no text says `craft:` or
/// `craft@craft` but the exceptions.
pub(super) fn switched() -> TempDir {
    let root = copy_of(&SHIPPED);
    let p = root.path();
    for rel in SHIPPED {
        rename(p, rel, "craft:", "craft-review:");
        rename(p, rel, "craft@craft", "craft-review@craft");
    }
    keep_exceptions(p, "craft-review:");
    name_plugin(p, "craft-review");
    let version = plugin_field(p, "version");
    for rel in MARKETPLACES {
        put(p, rel, &split(rel, &version, false).to_string());
    }
    root
}

/// Each exception's name as it was before `craft:` in its file was replaced by `to`.
fn keep_exceptions(p: &Path, to: &str) {
    for e in &EXCEPTIONS {
        let text = fs::read_to_string(p.join(e.file)).unwrap();
        let renamed = e.name.replace("craft:", to);
        assert!(text.contains(&renamed), "premise: {} is renamed", e.file);
        put(p, e.file, &text.replace(&renamed, e.name));
    }
}

/// The line that tells `source` held no `kind` of name.
fn unread(source: &str, kind: &str) -> String {
    format!(
        "FAIL  {source} :: no {kind} under `craft:`, `craft-review:`, `craft-developer:` read — {MISCONFIGURED}"
    )
}

pub(super) fn problems(root: &Path) -> Vec<String> {
    let r = check(run, root, &[]);
    assert_eq!(r.code, FAILED, "{}", r.out);
    let mut got: Vec<String> = r.err.lines().map(str::to_owned).collect();
    got.sort_unstable();
    got
}

#[test]
fn a_checkout_in_the_new_prefixes_alone_passes_with_each_skill_under_a_plugin_that_carries_it() {
    let root = switched();
    let p = root.path();
    append(
        p,
        "skills/nix-flakes/SKILL.md",
        "\ncraft-developer:nixos, craft-developer:refactoring, craft-review:refactoring, craft-review:memory, craft-review:rust-miri, craft-developer:<x>, other:nixos, craft-review@craft, craft-developer@craft.\n",
    );
    let r = check(run, p, &[]);
    assert_eq!((r.code, r.err.as_str()), (PASSED, ""));
}

#[test]
fn a_wrong_reference_of_each_kind_in_the_new_prefixes_is_named_at_its_place() {
    let root = switched();
    let p = root.path();
    append(
        p,
        "skills/nix-flakes/SKILL.md",
        "\ncraft-review:nixos and craft-developer:no-such-skill, then craft:memory.\n",
    );
    put(
        p,
        "skills/nix-flakes/sub/deep.md",
        "craft-developer:memory\n\nRun the `review` workflow.\n\nThe `craft-review:review` workflow with `intent=x`.\n\nThe `craft-developer:audit` workflow with `intent=x`.\n",
    );
    append(
        p,
        &format!("{AGENTS}/rust-miri.md"),
        "\ncraft-developer:rust-reviewer, craft-review:no-such-agent\n",
    );
    append(
        p,
        &format!("{ENGINES}/review.js"),
        "\n// craft-developer:review\n",
    );
    append(p, PI, "\ncraft-developer:memory\n");
    let mut got = problems(p);
    // The arguments' lines end in the list the binary takes.
    for l in &mut got {
        if let Some(at) = l.find(" — the binary refuses") {
            l.truncate(at);
        }
    }
    let launched = "names the wrong plugin — `craft-review` carries every workflow and agent";
    let memory = "craft-developer:memory names the wrong plugin — skills/deliveries.json gives the skill to `craft-review`";
    assert_eq!(
        got,
        [
            format!("FAIL  {AGENTS}/rust-miri :: craft-developer:rust-reviewer {launched}"),
            format!("FAIL  {AGENTS}/rust-miri :: dangling craft-review:no-such-agent"),
            format!("FAIL  {ENGINES}/review.js :: craft-developer:review {launched}"),
            format!("FAIL  {PI} :: {memory}"),
            "FAIL  skills/nix-flakes/SKILL.md :: craft-review:nixos names the wrong plugin — skills/deliveries.json gives the skill to `craft-developer`".to_owned(),
            "FAIL  skills/nix-flakes/SKILL.md :: craft:memory is written under the plugin's old name — this checkout ships `craft-review`".to_owned(),
            "FAIL  skills/nix-flakes/SKILL.md :: dangling craft-developer:no-such-skill".to_owned(),
            format!("FAIL  skills/nix-flakes/sub/deep.md :: craft-developer:audit {launched}"),
            format!("FAIL  skills/nix-flakes/sub/deep.md :: {memory}"),
            "FAIL  skills/nix-flakes/sub/deep.md :: line 3: `review` workflow named without the plugin prefix — the harness registers it only as `craft-review:review`".to_owned(),
            "FAIL  skills/nix-flakes/sub/deep.md :: line 5: `intent` is not an argument the `craft-review:review` workflow takes".to_owned(),
            "FAIL  skills/nix-flakes/sub/deep.md :: line 7: `intent` is not an argument the `craft-developer:audit` workflow takes".to_owned(),
        ]
    );
}

#[test]
fn a_directory_renamed_to_a_prefix_the_check_does_not_know_is_no_pass() {
    for (dirs, want) in [
        (
            vec!["skills"],
            vec![
                unread("skills/", "launch argument"),
                unread("skills/", "launch name"),
                unread("skills/", "reference"),
            ],
        ),
        (
            vec![AGENTS],
            vec![unread("integrations/claude-code/agents/", "reference")],
        ),
        (
            vec![ENGINES],
            vec![unread("integrations/claude-code/src/", "reference")],
        ),
        (
            vec!["content/prompts"],
            vec![unread("content/prompts/", "reference")],
        ),
        // The exceptions of the binary, and of the scripts below, renamed with them, are not said to be gone too.
        (
            vec!["cli/bin", "cli/crates"],
            vec![unread("the binary's non-test code", "reference")],
        ),
        (
            vec![
                "integrations/shared",
                "integrations/opencode/plugin",
                "integrations/pi",
            ],
            vec![unread("shipped host code", "reference")],
        ),
    ] {
        let root = copy_of(&SHIPPED);
        for dir in dirs {
            rename(root.path(), dir, "craft:", "crafted:");
        }
        assert_eq!(problems(root.path()), want);
    }
}

#[test]
fn a_checkout_that_holds_its_exceptions_open_prefixes_and_install_commands_alone_is_no_pass() {
    let root = copy_of(&SHIPPED);
    let p = root.path();
    let readme = fs::read_to_string(p.join("README.md")).unwrap();
    assert!(
        readme.contains("craft@craft"),
        "premise: the README installs"
    );
    for rel in SHIPPED {
        rename(p, rel, "craft:", "crafted:");
    }
    keep_exceptions(p, "crafted:");
    put(
        p,
        "cli/bin/craft/src/planted.rs",
        "const A: &str = \"craft:{x}\";\n",
    );
    put(p, "skills/nix-flakes/planted.md", "craft:{x}\n");
    put(p, "content/prompts/planted.md", "craft:{x}\n");
    put(p, "integrations/shared/planted.mjs", "// craft:{x}\n");
    append(p, &format!("{AGENTS}/rust-miri.md"), "\ncraft:{x}\n");
    append(p, &format!("{ENGINES}/review.js"), "\n// craft:{x}\n");
    let mut want = [
        "skills/",
        "integrations/claude-code/agents/",
        "integrations/claude-code/src/",
        "content/prompts/",
        "the binary's non-test code",
        "shipped host code",
        "README.md",
        "docs/",
        "integrations/codex/README.md",
        "evals/evals.json",
    ]
    .map(|source| unread(source, "reference"))
    .to_vec();
    want.push(unread("skills/", "launch name"));
    want.push(unread("skills/", "launch argument"));
    want.sort_unstable();
    assert_eq!(problems(p), want);
}

#[test]
fn a_manifest_naming_no_plugin_that_carries_the_workflows_and_agents_is_refused() {
    for name in ["crafted", "craft-developer"] {
        let root = copy_of(&SHIPPED);
        name_plugin(root.path(), name);
        assert_eq!(
            problems(root.path()),
            [format!(
                "FAIL  {MANIFEST} :: names the plugin `{name}`, not one that carries the workflows and agents: `craft` or `craft-review`"
            )]
        );
    }
}
