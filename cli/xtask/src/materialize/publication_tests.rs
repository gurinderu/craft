//! Run the publication steps over the three release layouts and by the plugin's name in the tag (realm @nick/craft, node
//! #1112). Only the tools at the shell boundary are replaced; the steps that read real refs are in `refs`.
use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::Command;

use crate::exe::write_executable;
use crate::scratch::{dir, put};

mod refs;
mod wiring;

const GUARD: &str = "require a release tag";
const MANIFEST: &str = "integrations/claude-code/.claude-plugin/plugin.json";

/// The release job of `plugin`.
fn workflow(plugin: &str) -> String {
    let file = format!(".github/workflows/{plugin}-plugin.yml");
    fs::read_to_string(crate::root().join(file)).unwrap()
}

/// The text of the step `name`.
fn named<'a>(workflow: &'a str, name: &str) -> &'a str {
    let header = format!("name: {name}");
    workflow
        .split("\n      - ")
        .find(|step| step.lines().next() == Some(&header))
        .unwrap_or_else(|| panic!("missing step {name}"))
}

/// Read the named step's `run: |` block or its one line.
fn body(workflow: &str, name: &str) -> String {
    let (_, script) = named(workflow, name)
        .split_once("\n        run: ")
        .expect("a script");
    let Some(script) = script.strip_prefix("|\n") else {
        return script.lines().next().unwrap().to_owned();
    };
    script
        .lines()
        .take_while(|l| l.is_empty() || l.starts_with("          "))
        .map(|l| l.strip_prefix("          ").unwrap_or(l))
        .collect::<Vec<_>>()
        .join("\n")
}

/// What the step `name` runs under alone, its `if:`; none when it always runs.
fn condition(workflow: &str, name: &str) -> Option<String> {
    let (_, step) = workflow.split_once(&format!("name: {name}\n"))?;
    let said = step.lines().next()?.strip_prefix("        if: ")?;
    Some(said.to_owned())
}

/// The stand-ins, `name` what the tag's manifest calls the plugin.
fn tools(bin: &Path, name: &str) {
    fs::create_dir(bin).unwrap();
    for tool in ["bash", "cut", "tail"] {
        let path = std::env::split_paths(&std::env::var_os("PATH").unwrap())
            .map(|p| p.join(tool))
            .find(|p| p.is_file())
            .unwrap();
        symlink(path, bin.join(tool)).unwrap();
    }
    let record = r#"printf '%s\n' "${0##*/}" "$PWD" "${CARGO_TARGET_DIR-}" "$@" >> "$LOG""#;
    write_executable(
        &bin.join("git"),
        r#"#!/bin/sh
case "$1" in
    ls-remote) printf 'abcd\trefs/tags/%s\n' "$REF" ;;
    rev-parse) echo abcd ;;
    config) : ;;
    push) printf '%s\n' git "$@" >> "$LOG" ;;
    *) exit 1 ;;
esac
"#,
    )
    .unwrap();
    write_executable(&bin.join("cargo"), &format!("#!/bin/sh\n{record}\n")).unwrap();
    write_executable(
        &bin.join("node"),
        &format!(
            r#"#!/bin/sh
case "$1 $2" in
    "-p "*{MANIFEST}*.name*) echo '{name}'; exit 0 ;;
    "-p "*) echo 1.2.3; exit 0 ;;
esac
{record}
"#
        ),
    )
    .unwrap();
}

/// What the job of `plugin` asked of cargo, node and git for a tag that holds `file` and names the plugin `name`, the
/// runner's directory written `@`; or, when a step failed, false, its name and what it said.
fn publish(plugin: &str, commit: &str, file: &str, name: &str) -> (bool, String) {
    let workflow = workflow(plugin);
    let temp = dir();
    let runner = temp.path().canonicalize().unwrap();
    let root = runner.join("release checkout");
    put(&root, file, "");
    put(&root, MANIFEST, "");
    let bin = runner.join("bin");
    tools(&bin, name);
    let handed = runner.join("handed");
    put(&runner, "handed", "");
    for step in [GUARD, commit, "push"] {
        let env = fs::read_to_string(&handed).unwrap();
        if let Some(said) = condition(&workflow, step) {
            assert_eq!(said, TWO_PLUGINS, "{step}");
            if !env.lines().any(|l| l == "NAME=craft-review") {
                continue;
            }
        }
        let ran = Command::new(bin.join("bash"))
            .args(["-e", "-c", &body(&workflow, step)])
            .current_dir(&root)
            .env_clear()
            .env("PATH", &bin)
            .envs(wiring::given(&workflow, step))
            .env("GITHUB_REPOSITORY", "o/r")
            .env("RUNNER_TEMP", &runner)
            .env("LOG", runner.join("log"))
            .env("GITHUB_ENV", &handed)
            .envs(
                env.lines()
                    .map(|l| l.split_once('=').expect("Actions KEY=value")),
            )
            .output()
            .unwrap();
        if !ran.status.success() {
            let (out, err) = (ran.stdout, ran.stderr);
            let said = [out, err].map(|s| String::from_utf8_lossy(&s).into_owned());
            let said = format!("{step}: {}", said.concat().trim());
            assert!(!runner.join("log").exists(), "{plugin}: {said}");
            return (false, said);
        }
    }
    let log = fs::read_to_string(runner.join("log")).unwrap_or_default();
    (true, log.replace(runner.to_str().unwrap(), "@"))
}

/// The words of `calls`, one to a line, as the stand-ins write what they were asked.
fn asked(calls: &[&[&str]]) -> String {
    calls
        .iter()
        .flat_map(|call| call.iter())
        .map(|word| format!("{word}\n"))
        .collect()
}

const TO: &str = "https://x-access-token:token@github.com/o/r.git";
const CLAUDE_CODE: [&str; 4] = [
    "claude-code",
    "commit the materialized delivery",
    "cli/xtask/src/materialize.rs",
    "craft v1.2.3 (abcd): the Claude Code plugin with its symlinks dereferenced",
];
const OPENCODE: [&str; 4] = [
    "opencode",
    "commit and tag the package",
    "cli/xtask/src/materialize/opencode.rs",
    "craft v1.2.3 (abcd): the OpenCode 2.x package",
];
const CODEX: [&str; 4] = [
    "codex",
    "commit and tag the two plugins",
    "cli/xtask/src/materialize/codex.rs",
    "craft v1.2.3 (abcd): the two Codex plugins",
];
/// The condition of a Codex step that only the two plugins need.
const TWO_PLUGINS: &str = "env.NAME == 'craft-review'";

/// The whole delivery's one commit, by the materializer of each layout, and its `push`.
fn check_layouts([plugin, commit, rust_file, message]: [&str; 4], push: &[&str]) {
    let branch = format!("{plugin}-plugin");
    let command = format!("materialize-{plugin}");
    let shared = format!("integrations/shared/{command}.mjs");
    let lib = format!("lib/{command}.mjs");
    let args = ["--branch", &branch, "--message", message];
    for (file, tool) in [
        (
            rust_file,
            &[
                "cargo",
                "@/release checkout/cli",
                "@/target",
                "xtask",
                &command,
            ][..],
        ),
        (&shared, &["node", "@/release checkout", "", &shared]),
        (&lib, &["node", "@/release checkout", "", &lib]),
    ] {
        assert_eq!(
            publish(plugin, commit, file, "craft"),
            (true, asked(&[tool, &args, push])),
            "{file}"
        );
    }
}

#[test]
fn claude_code_commits_with_the_checked_out_materializer() {
    let head = "refs/heads/claude-code-plugin:refs/heads/claude-code-plugin";
    check_layouts(CLAUDE_CODE, &["git", "push", TO, head]);
}

#[test]
fn opencode_commits_with_the_materializer_from_the_release_tag_step() {
    let head = "refs/heads/opencode-plugin:refs/heads/opencode-plugin";
    let tag = "refs/tags/opencode-v1.2.3:refs/tags/opencode-v1.2.3";
    check_layouts(OPENCODE, &["git", "push", "--atomic", TO, head, tag]);
}

/// Each on a branch of its own, both pushed or neither; claude-code-plugin stays for those who installed `craft`.
#[test]
fn under_craft_review_claude_codes_two_plugins_go_to_their_own_branches_at_once() {
    let [plugin, commit, file, message] = CLAUDE_CODE;
    let cargo = [
        "cargo",
        "@/release checkout/cli",
        "@/target",
        "xtask",
        "materialize-claude-code",
    ];
    let args = |branch, word| ["--branch", branch, "--message", message, "--plugin", word];
    assert_eq!(
        publish(plugin, commit, file, "craft-review"),
        (
            true,
            asked(&[
                &cargo,
                &args("claude-code-review", "review"),
                &cargo,
                &args("claude-code-developer", "developer"),
                &["git", "push", "--atomic", TO],
                &[
                    "refs/heads/claude-code-review:refs/heads/claude-code-review",
                    "refs/heads/claude-code-developer:refs/heads/claude-code-developer",
                ],
            ])
        )
    );
}

#[test]
fn under_craft_review_opencodes_two_plugins_go_to_its_one_branch_and_tag() {
    let [plugin, commit, file, message] = OPENCODE;
    assert_eq!(
        publish(plugin, commit, file, "craft-review"),
        (
            true,
            asked(&[
                &["cargo", "@/release checkout/cli", "@/target", "xtask"],
                &["materialize-opencode", "--branch", "opencode-plugin"],
                &["--message", message, "--plugin", "both"],
                &["git", "push", "--atomic", TO],
                &[
                    "refs/heads/opencode-plugin:refs/heads/opencode-plugin",
                    "refs/tags/opencode-v1.2.3:refs/tags/opencode-v1.2.3",
                ],
            ])
        )
    );
}

#[test]
fn under_craft_review_codexs_two_plugins_go_to_one_branch_and_tag_at_once() {
    let [plugin, commit, file, message] = CODEX;
    assert_eq!(
        publish(plugin, commit, file, "craft-review"),
        (
            true,
            asked(&[
                &["cargo", "@/release checkout/cli", "@/target", "xtask"],
                &["materialize-codex", "--branch", "codex-plugin"],
                &["--message", message, "--plugin", "both"],
                &["git", "push", "--atomic", TO],
                &[
                    "refs/heads/codex-plugin:refs/heads/codex-plugin",
                    "refs/tags/codex-v1.2.3:refs/tags/codex-v1.2.3",
                ],
            ])
        )
    );
}

/// Codex installs the repository root under `craft`: nothing is built, fetched or pushed, for a tag with no cli/xtask too.
#[test]
fn under_craft_codexs_job_succeeds_and_every_step_after_the_guard_is_skipped() {
    let [plugin, commit, ..] = CODEX;
    assert_eq!(
        publish(plugin, commit, "README.md", "craft"),
        (true, String::new())
    );
    let workflow = workflow(plugin);
    let (_, after) = workflow.split_once(&format!("name: {GUARD}\n")).unwrap();
    let steps: Vec<&str> = after.split("\n      - ").skip(1).collect();
    let names: Vec<_> = steps.iter().filter_map(|s| s.lines().next()).collect();
    assert!(names[0].starts_with("uses: dtolnay/rust-toolchain@"));
    assert_eq!(
        names[1..],
        [
            "name: fetch the branch head and the tag",
            &format!("name: {commit}"),
            "name: validate the committed tree",
            "name: push",
        ]
    );
    for step in steps {
        let only = format!("\n        if: {TWO_PLUGINS}\n");
        assert!(step.contains(&only), "{step}");
    }
}

/// An older release is refused before a commit is made, and a wrong commit before the push; no step has a condition.
#[test]
fn opencodes_steps_run_always_and_in_the_order_their_refusals_need() {
    let workflow = workflow("opencode");
    let (_, steps) = workflow.split_once(&format!("name: {GUARD}\n")).unwrap();
    let names: Vec<_> = steps
        .lines()
        .filter_map(|l| l.strip_prefix("      - "))
        .collect();
    assert_eq!(
        names,
        [
            "name: fetch the branch head and the package tag",
            "name: commit and tag the package",
            "name: validate the committed tree",
            "name: push",
        ]
    );
    assert!(!workflow.contains("\n        if: ") && !workflow.contains("continue-on-error"));
}

#[test]
fn a_tag_that_names_the_plugin_otherwise_publishes_nothing() {
    for [plugin, commit, file, _] in [CLAUDE_CODE, OPENCODE, CODEX] {
        for name in ["", "craft-developer", "craft-review2"] {
            assert_eq!(
                publish(plugin, commit, file, name),
                (
                    false,
                    format!(
                        "{GUARD}: ::error::tag 'v1.2.3' names the plugin '{name}', neither craft nor craft-review: nothing is published"
                    )
                )
            );
        }
    }
}
