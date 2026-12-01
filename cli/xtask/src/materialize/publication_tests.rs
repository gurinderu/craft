//! Run the publication steps over the three release layouts. Only the tools at the shell boundary are replaced.
use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::Command;

use crate::exe::write_executable;
use crate::scratch::{dir, put};

/// Read the named step's literal `run: |` block, never the fetch, validation or push steps.
fn body(workflow: &str, name: &str) -> String {
    let header = format!("name: {name}");
    let step = workflow
        .split("\n      - ")
        .find(|step| step.lines().next() == Some(&header))
        .unwrap_or_else(|| panic!("missing step {name}"));
    let (_, script) = step
        .split_once("\n        run: |\n")
        .expect("literal run block");
    script
        .lines()
        .take_while(|l| l.is_empty() || l.starts_with("          "))
        .map(|l| l.strip_prefix("          ").unwrap_or(l))
        .collect::<Vec<_>>()
        .join("\n")
}

fn tools(bin: &Path) {
    fs::create_dir(bin).unwrap();
    for tool in ["bash", "cut", "tail"] {
        let path = std::env::split_paths(&std::env::var_os("PATH").unwrap())
            .map(|p| p.join(tool))
            .find(|p| p.is_file())
            .unwrap();
        symlink(path, bin.join(tool)).unwrap();
    }
    write_executable(
        &bin.join("git"),
        r#"#!/bin/sh
case "$1" in
    ls-remote) printf 'abcd\trefs/tags/%s\n' "$REF" ;;
    rev-parse) echo abcd ;;
    config) : ;;
    *) exit 1 ;;
esac
"#,
    )
    .unwrap();
    let record = r#"printf '%s\n' "${0##*/}" "$PWD" "${CARGO_TARGET_DIR-}" "$@" >> "$LOG""#;
    write_executable(&bin.join("cargo"), &format!("#!/bin/sh\n{record}\n")).unwrap();
    write_executable(
        &bin.join("node"),
        &format!("#!/bin/sh\nif [ \"$1\" = -p ]; then echo 1.2.3; exit 0; fi\n{record}\n"),
    )
    .unwrap();
}

fn run(step: &str, script: &str, root: &Path, runner: &Path, branch: &str, env: &str) {
    let bin = runner.join("bin");
    let ran = Command::new(bin.join("bash"))
        .args(["-e", "-c", script])
        .current_dir(root)
        .env_clear()
        .env("PATH", bin)
        .env("REF", "v1.2.3")
        .env("BRANCH", branch)
        .env("RUNNER_TEMP", runner)
        .env("LOG", runner.join("log"))
        .env("GITHUB_ENV", runner.join(step))
        .envs(
            env.lines()
                .map(|l| l.split_once('=').expect("Actions KEY=value")),
        )
        .output()
        .unwrap();
    assert!(
        ran.status.success(),
        "{branch}: {step}: {}{}",
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(&ran.stderr)
    );
}

fn check_layouts(plugin: &str, rust_file: &str, commit: &str, description: &str) {
    let branch = format!("{plugin}-plugin");
    let workflow =
        fs::read_to_string(crate::root().join(format!(".github/workflows/{branch}.yml"))).unwrap();
    let command = format!("materialize-{plugin}");
    let shared = format!("integrations/shared/{command}.mjs");
    let lib = format!("lib/{command}.mjs");
    for file in [rust_file, &shared, &lib] {
        let temp = dir();
        let runner = temp.path().canonicalize().unwrap();
        let root = runner.join("release checkout");
        put(&root, file, "");
        tools(&runner.join("bin"));
        let run_step =
            |step: &str, env: &str| run(step, &body(&workflow, step), &root, &runner, &branch, env);
        let mut env = String::new();
        if plugin == "opencode" {
            let select = "require a release tag";
            run_step(select, "");
            env = fs::read_to_string(runner.join(select)).expect("selector wrote GITHUB_ENV");
            let selected = if file == rust_file { "xtask" } else { file };
            assert!(
                env.lines()
                    .any(|l| l.strip_prefix("MATERIALIZER=") == Some(selected)),
                "{file}: {env}"
            );
        }
        run_step(commit, &env);
        let invocation = if file == rust_file {
            format!(
                "cargo\n{}/cli\n{}/target\nxtask\n{command}",
                root.display(),
                runner.display()
            )
        } else {
            format!("node\n{}\n\n{file}", root.display())
        };
        let message = format!("craft v1.2.3 (abcd): {description}");
        assert_eq!(
            fs::read_to_string(runner.join("log")).unwrap(),
            format!("{invocation}\n--branch\n{branch}\n--message\n{message}\n"),
            "{branch}: {file}"
        );
    }
}

#[test]
fn claude_code_commits_with_the_checked_out_materializer() {
    check_layouts(
        "claude-code",
        "cli/xtask/src/materialize.rs",
        "commit the materialized delivery",
        "the Claude Code plugin with its symlinks dereferenced",
    );
}

#[test]
fn opencode_commits_with_the_materializer_from_the_release_tag_step() {
    check_layouts(
        "opencode",
        "cli/xtask/src/materialize/opencode.rs",
        "commit and tag the package",
        "the OpenCode 2.x package",
    );
}
