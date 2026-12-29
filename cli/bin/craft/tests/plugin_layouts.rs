//! `craft review run` against craft as each host installs it, every symlink gone (realm @nick/craft,
//! node #500): Codex copies the repository root and drops the Claude Code delivery's links to
//! `skills/`, `integrations/shared/`, `content/` and `integrations/claude-code/src/`, leaving only `integrations/claude-code/agents/` real; the
//! Claude Code release branch holds the delivery with those links made real directories. On both, a
//! review run by a stand-in `codex` (the smallest answer each task's schema allows) reaches its
//! verdict, the tasks are told of skills that exist and given the agents' bodies, and the run is
//! filed through the plugin's own `integrations/shared/`. The OpenCode 2.x package (`cargo xtask materialize-opencode`) is
//! a third layout: `bin/craft` hands the binary the package root, which holds the Claude Code
//! manifest under `integrations/claude-code` and the shared parts at its own root.
#![expect(
    clippy::unwrap_used,
    reason = "the fixture helpers fail the test loudly, like the tests they serve"
)]

#[path = "plugin_layouts/agy.rs"]
mod agy;
#[cfg(unix)]
#[path = "plugin_layouts/agy_package.rs"]
mod agy_package;
mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

use craft_review::prompts::holds_skills;

/// Stand-in `codex exec` and `agy`: append the prompt to `FAKE_LOG` and return a minimal
/// schema-shaped answer in the output file or stream respectively.
const SCHEMA_HOST: &str = r"#!/usr/bin/env node
const fs = require('node:fs')
const argv = process.argv.slice(2)
const at = f => argv[argv.indexOf(f) + 1]
const fill = s => {
  if (!s || typeof s !== 'object') return null
  if (Array.isArray(s.enum)) return s.enum[0]
  if ('const' in s) return s.const
  if (s.anyOf) return fill(s.anyOf.find(x => x.type === 'null') ?? s.anyOf[0])
  const t = Array.isArray(s.type) ? (s.type.includes('null') ? 'null' : s.type[0]) : s.type
  if (t === 'object') return Object.fromEntries(Object.entries(s.properties ?? {}).map(([k, v]) => [k, fill(v)]))
  return { array: [], string: '', integer: s.minimum ?? 0, number: s.minimum ?? 0, boolean: false }[t] ?? null
}
const input = fs.readFileSync(0, 'utf8')
if (argv.includes('--input-format')) {
  const prompt = JSON.parse(input).message.content
  fs.appendFileSync(process.env.FAKE_LOG, prompt + '\n')
  if (at('--model') !== 'gemini-test') process.exit(1)
  const result = {status:'SUCCESS',response:'OK'}
  if (argv.includes('--json-schema')) {
    if (!prompt.includes('Keep the reviewed checkout read-only')) process.exit(1)
    const schema = JSON.parse(fs.readFileSync(at('--json-schema'), 'utf8'))
    const required = s => s.type === 'object' ? {...s, properties:Object.fromEntries(
      (s.required ?? []).map(k => [k,required(s.properties[k])]))} : s
    result.structured_output = fill(required(schema))
  }
  console.log(JSON.stringify({event:'result',result}))
} else {
  fs.appendFileSync(process.env.FAKE_LOG, input + '\n')
  fs.writeFileSync(at('-o'), JSON.stringify(fill(JSON.parse(fs.readFileSync(at('--output-schema'), 'utf8')))))
}
";

fn checkout() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn git(dir: &Path, args: &[&str]) {
    let _out = git_out(dir, args);
}

fn git_out(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.com")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.com")
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}");
    String::from_utf8(out.stdout).unwrap()
}

/// The checkout's tracked files as Codex installs them: no symlink, and none of `cli/`.
fn codex_copy(to: &Path) {
    let from = checkout();
    for line in git_out(&from, &["ls-files", "-s"]).lines() {
        let (meta, file) = line.split_once('\t').unwrap();
        if meta.starts_with("120000") || file.starts_with("cli/") {
            continue;
        }
        let dest = to.join(file);
        std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
        std::fs::copy(from.join(file), &dest).unwrap();
    }
}

/// `dir` copied under `to`, recursively.
fn copy_dir(dir: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let dest = to.join(path.file_name().unwrap());
        if path.is_dir() {
            copy_dir(&path, &dest);
        } else {
            std::fs::copy(&path, &dest).unwrap();
        }
    }
}

/// A repository whose branch adds an indexing bug over `origin/main`.
fn reviewed(dir: &Path) {
    std::fs::create_dir_all(dir.join("src")).unwrap();
    git(dir, &["init", "-q", "-b", "main"]);
    std::fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"s\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .unwrap();
    std::fs::write(dir.join("src/lib.rs"), "pub fn f() -> u8 { 1 }\n").unwrap();
    git(dir, &["add", "."]);
    git(dir, &["commit", "-qm", "init"]);
    git(dir, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    std::fs::write(
        dir.join("src/lib.rs"),
        "pub fn f(x: &[u8]) -> u8 { x[1] }\n",
    )
    .unwrap();
    git(dir, &["commit", "-qam", "feat: index"]);
}

/// The review run with the stand-in Codex and `root` as the plugin, to its verdict: the answer,
/// every task's prompt, and the home the run was filed under.
fn review(tmp: &Path, root: &Path) -> (String, String, PathBuf) {
    let (repo, home, log) = (tmp.join("repo"), tmp.join("home"), tmp.join("prompts"));
    reviewed(&repo);
    std::fs::create_dir_all(&home).unwrap();
    let fake = tmp.join("codex");
    common::write_executable(&fake, SCHEMA_HOST).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_craft"))
        .env("CRAFT_CODE_GRAPH", "")
        .args([
            "review",
            "run",
            "--backend",
            "codex",
            "--no-preflight",
            "--base",
            "origin/main",
        ])
        .args(["--no-gate", "--no-recall", "--depth", "light", "--cwd"])
        .arg(&repo)
        .arg("--host-bin")
        .arg(&fake)
        .arg("--craft-root")
        .arg(root)
        .env("HOME", &home)
        .env("FAKE_LOG", &log)
        .env_remove("CLAUDE_PLUGIN_ROOT")
        .env_remove("CRAFT_ROOT")
        .output()
        .unwrap();
    let answer = String::from_utf8(out.stdout).unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "{answer}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    (answer, std::fs::read_to_string(&log).unwrap(), home)
}

/// Every `<root>…` path the prompts name, up to its first space or backtick.
fn named(prompts: &str, root: &Path) -> Vec<PathBuf> {
    let root = root.display().to_string();
    prompts
        .split(&root)
        .skip(1)
        .map(|rest| rest.split([' ', '`', '\n', ',']).next().unwrap_or_default())
        .map(|rest| PathBuf::from(format!("{root}{}", rest.trim_end_matches([':', '.']))))
        .collect()
}

/// A finished review over `root`: a verdict, skills that exist, the Rust rubric named by its file
/// (a lens runs on the host's task agent, no reviewer agent's body), a filed record.
fn assert_reviewed(tmp: &Path, root: &Path) {
    assert!(holds_skills(root), "the delivery is taken as the review's");
    let (answer, prompts, home) = review(tmp, root);
    // A light round never approves: a clean one is a Warning naming that cap.
    assert!(
        answer.starts_with("## Verdict\n\n⚠️ Warning — a light round (depth=light) never approves"),
        "{answer}"
    );
    let skills = named(&prompts, root);
    assert!(!skills.is_empty(), "the prompts name the plugin's files");
    for path in skills
        .iter()
        .filter(|p| !p.to_string_lossy().contains("<name>"))
    {
        assert!(path.exists(), "{} is named but missing", path.display());
    }
    assert!(
        prompts.contains("=== INLINED RUBRIC: rust-review ==="),
        "core rust rubric is inlined directly"
    );
    assert!(
        skills
            .iter()
            .any(|p| p.ends_with("skills/rust-review/concurrency.md")
                || p.ends_with("skills/rust-review/unsafe.md")),
        "a topic rubric file still resolves under the installed layout: {skills:?}"
    );
    assert!(!prompts.contains("You are a senior Rust reviewer."));
    let records = std::fs::read_dir(home.join(".craft/runs")).unwrap();
    let filed = records
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .any(|n| n.ends_with("-workflow-review.json"));
    assert!(filed, "the run's record was filed");
}

#[test]
fn a_codex_install_without_symlinks_resolves_each_plugin_part_where_it_is() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("plugin");
    codex_copy(&root);
    assert!(!root.join("integrations/claude-code/skills").exists());
    assert_reviewed(tmp.path(), &root);
}

#[test]
fn the_materialized_claude_code_delivery_resolves_under_itself() {
    let tmp = tempfile::tempdir().unwrap();
    let copy = tmp.path().join("copy");
    codex_copy(&copy);
    let delivery = copy.join("integrations/claude-code");
    for shared in ["skills", "integrations/shared", "content"] {
        copy_dir(&copy.join(shared), &delivery.join(shared));
    }
    copy_dir(
        &delivery.join("src"),
        &delivery.join("integrations/claude-code/src"),
    );
    std::fs::remove_dir_all(delivery.join("src")).unwrap();
    let root = tmp.path().join("delivery");
    std::fs::rename(&delivery, &root).unwrap();
    std::fs::remove_dir_all(&copy).unwrap();
    assert_reviewed(tmp.path(), &root);
}

#[test]
fn the_opencode_package_is_a_plugin_root_the_review_runs_over() {
    let tmp = tempfile::tempdir().unwrap();
    let laid = tmp.path().join("laid");
    std::fs::create_dir_all(&laid).unwrap();
    // The release's own layout, `cargo xtask materialize-opencode --lay`, built in a target directory of its own: the
    // `cargo test` running this one holds the workspace's.
    let out = Command::new(env!("CARGO"))
        .args(["run", "--quiet", "--locked", "--package", "xtask", "--"])
        .args(["materialize-opencode", "--lay"])
        .arg(&laid)
        .env(
            "CARGO_TARGET_DIR",
            Path::new(env!("CARGO_TARGET_TMPDIR")).join("xtask"),
        )
        .current_dir(checkout().join("cli"))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let root = PathBuf::from(String::from_utf8(out.stdout).unwrap().trim());
    let manifest = std::fs::read_to_string(root.join("package.json")).unwrap();
    assert!(!manifest.contains("\"dependencies\""), "{manifest}");
    assert_reviewed(tmp.path(), &root);
}

#[test]
fn agy_runs_the_packaged_review_after_the_source_package_is_gone() {
    let tmp = tempfile::tempdir().unwrap();
    let package = tmp.path().join("package");
    let root = tmp.path().join("installed");
    let made = Command::new("sh")
        .arg(checkout().join("integrations/agy/package.sh"))
        .arg(&package)
        .status()
        .unwrap();
    assert!(made.success());
    std::fs::rename(package, &root).unwrap();
    let fake = tmp.path().join("agy");
    common::write_executable(&fake, SCHEMA_HOST).unwrap();
    let repo = tmp.path().join("repo");
    let log = tmp.path().join("log");
    reviewed(&repo);
    let out = Command::new("sh")
        .arg(root.join("run.sh"))
        .args([
            "review",
            "--base",
            "origin/main",
            "--no-gate",
            "--no-recall",
            "--depth",
            "light",
        ])
        .env("HOME", tmp.path())
        .env("CRAFT_BIN", env!("CARGO_BIN_EXE_craft"))
        .env("CRAFT_ROOT", "wrong")
        .env("CRAFT_AGY_BIN", fake)
        .env("CRAFT_AGY_MODELS", "gemini-test")
        .env("CRAFT_CODE_GRAPH", "")
        .env("FAKE_LOG", &log)
        .current_dir(repo)
        .output()
        .unwrap();
    let answer = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success() && answer.contains("Warning — a light round"),
        "{answer} {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let prompts = std::fs::read_to_string(log).unwrap();
    assert!(prompts.contains("Reply with the single word OK"));
    assert!(holds_skills(&root.join("craft")), "taken as the review's");
    let rubric = root.join("craft/skills/rust-review/SKILL.md");
    assert!(rubric.is_file());
    assert!(prompts.contains("=== INLINED RUBRIC: rust-review ==="));
    let specialty = root.join("craft/skills/rust-review/unsafe.md");
    assert!(specialty.is_file() && prompts.contains(specialty.to_str().unwrap()));
    assert!(root.join("craft/agents/rust-reviewer.md").is_file());
}
