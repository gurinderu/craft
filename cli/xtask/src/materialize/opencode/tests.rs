use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use super::{PACKAGE_NAME, lay, package_files, package_json, release_version, scripts_named};
use crate::materialize::{OPENCODE, run_opencode};
use crate::scratch::{self, Ran, dir, git, put};

fn checkout() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

/// A repository with the smallest package the layout accepts, at release `version`.
pub(in crate::materialize) fn repo(version: &str) -> tempfile::TempDir {
    let d = dir();
    let root = d.path();
    for (f, text) in [
        (
            ".release-please-manifest.json",
            format!("{{\".\":\"{version}\"}}"),
        ),
        (
            "package.json",
            "{\"name\":\"craft\",\"scripts\":{\"prepare\":\"x\"}}".to_owned(),
        ),
        (
            "integrations/opencode/plugin/index.ts",
            "import { x } from './x.ts'\n".to_owned(),
        ),
        (
            "integrations/opencode/plugin/x.ts",
            "await import('../../../integrations/shared/run.mjs')\n".to_owned(),
        ),
        ("integrations/opencode/plugin/x.test.mjs", String::new()),
        ("integrations/opencode/plugin/tui/tui.mjs", String::new()),
        ("integrations/opencode/agents/a.md", "agent".to_owned()),
        (
            "integrations/opencode/commands/craft-review.md",
            "command".to_owned(),
        ),
        (
            "integrations/claude-code/agents/rust-reviewer.md",
            "rubric".to_owned(),
        ),
        (
            "integrations/claude-code/.claude-plugin/plugin.json",
            "{\"name\":\"craft\"}".to_owned(),
        ),
        ("integrations/shared/run.mjs", String::new()),
        ("integrations/shared/check-other.mjs", String::new()),
        ("content/profiles/rust.json", "{}".to_owned()),
        ("skills/rust-review/SKILL.md", "skill".to_owned()),
        ("skills/codex-review/SKILL.md", "codex only".to_owned()),
        ("skills/codex-triage/SKILL.md", "codex only".to_owned()),
        ("skills/codex-audit/SKILL.md", "codex only".to_owned()),
        ("skills/craft/SKILL.md", "switch".to_owned()),
        ("skills/craft/codex.md", "codex body".to_owned()),
        (
            "integrations/opencode/skills/craft/SKILL.md",
            "opencode body".to_owned(),
        ),
        ("skills/no-skill/notes.md", "no SKILL.md here".to_owned()),
        ("bin/craft", "#!/bin/sh\n".to_owned()),
        ("integrations/shared/craft-cli.sh", "#!/bin/sh\n".to_owned()),
        ("integrations/shared/craft-fetch.sh", String::new()),
        ("integrations/shared/craft-fetch-http.sh", String::new()),
        ("integrations/shared/craft-hook-repo.sh", String::new()),
    ] {
        put(root, f, &text);
    }
    fs::set_permissions(root.join("bin/craft"), fs::Permissions::from_mode(0o755)).unwrap();
    git(root, &["init", "-q", "-b", "main"]);
    git(root, &["config", "user.name", "t"]);
    git(root, &["config", "user.email", "t@t"]);
    git(root, &["config", "commit.gpgsign", "false"]);
    // No background housekeeping: a commit's auto maintenance runs detached and writes under
    // `.git` on its own timing, which a byte-for-byte snapshot of the checkout would catch.
    git(root, &["config", "maintenance.auto", "false"]);
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "init"]);
    d
}

fn run(root: &Path, args: &[&str]) -> Ran {
    scratch::run(run_opencode, root, args)
}

fn tagged_commit(root: &Path) -> String {
    git(
        root,
        &[
            "rev-parse",
            "--verify",
            "refs/tags/opencode-v1.2.3^{commit}",
        ],
    )
}

#[test]
fn lay_can_retry_after_manifest_generation_fails() {
    crate::materialize::output_tests::retry(
        repo("1.2.3").path(),
        "opencode",
        ".release-please-manifest.json",
        "package.json",
        run,
    );
}

#[test]
fn lay_makes_a_new_package_directory() {
    crate::materialize::output_tests::fresh(repo("1.2.3").path(), "opencode", "package.json", run);
}

#[test]
fn lay_refuses_a_package_directory_that_is_a_link() {
    crate::materialize::output_tests::linked(repo("1.2.3").path(), "opencode", run);
}

#[test]
fn lay_refuses_linked_and_overlapping_output() {
    crate::materialize::output_tests::overlap(repo("1.2.3").path(), "opencode", run);
}

#[test]
fn a_plugin_is_refused_and_nothing_laid() {
    let (r, into) = (repo("1.2.3"), dir());
    let to = into.path().to_str().unwrap();
    let usage = format!(
        "{OPENCODE}: usage: {OPENCODE} --branch <name> --message <text>   (or {OPENCODE} --lay <dir>)\n"
    );
    for plugin in ["review", "developer"] {
        let ran = run(r.path(), &["--lay", to, "--plugin", plugin]);
        assert_eq!(ran.code, 1, "{plugin}: {}", ran.out);
        assert_eq!(ran.err, usage, "{plugin}");
        assert_eq!(fs::read_dir(into.path()).unwrap().count(), 0, "{plugin}");
    }
}

#[test]
fn the_branchs_commit_is_the_package_tagged_with_the_release_version() {
    let r = repo("1.2.3");
    let root = r.path();
    let ran = run(
        root,
        &["--branch", "opencode-plugin", "--message", "v1.2.3"],
    );
    assert_eq!(ran.code, 0, "{}", ran.err);
    let head = git(root, &["rev-parse", "opencode-plugin"]);
    assert_eq!(tagged_commit(root), head);
    assert_eq!(
        ran.out,
        format!("{OPENCODE}: opencode-plugin at {head}, tagged opencode-v1.2.3\n")
    );
    let tree = git(root, &["ls-tree", "-r", "opencode-plugin"]);
    let paths: Vec<&str> = tree.lines().filter_map(|l| l.split('\t').nth(1)).collect();
    assert_eq!(
        paths,
        [
            "bin/craft",
            "content/profiles/rust.json",
            "integrations/claude-code/.claude-plugin/plugin.json",
            "integrations/claude-code/agents/rust-reviewer.md",
            "integrations/opencode/agents/a.md",
            "integrations/opencode/commands/craft-review.md",
            "integrations/opencode/plugin/index.ts",
            "integrations/opencode/plugin/tui/tui.mjs",
            "integrations/opencode/plugin/x.ts",
            "integrations/shared/craft-cli.sh",
            "integrations/shared/craft-fetch-http.sh",
            "integrations/shared/craft-fetch.sh",
            "integrations/shared/craft-hook-repo.sh",
            "integrations/shared/run.mjs",
            "package.json",
            "skills/craft/SKILL.md",
            "skills/rust-review/SKILL.md",
        ]
    );
    assert!(
        tree.lines()
            .any(|l| l.starts_with("100755") && l.ends_with("\tbin/craft"))
    );
    let pkg: serde_json::Value =
        serde_json::from_str(&git(root, &["show", "opencode-plugin:package.json"])).unwrap();
    assert_eq!(pkg["name"], PACKAGE_NAME);
    assert_eq!(pkg["version"], "1.2.3");
    assert!(pkg.get("scripts").is_none());
    assert_eq!(
        git(root, &["show", "opencode-plugin:skills/craft/SKILL.md"]),
        "opencode body",
        "OpenCode's own entry skill, not the checkout's switch"
    );
    assert_eq!(
        git(root, &["status", "--porcelain"]),
        "",
        "the checkout's index and files are untouched"
    );
}

#[test]
fn a_rerun_keeps_the_commit_and_its_tag_and_a_tag_already_elsewhere_is_refused() {
    let r = repo("1.2.3");
    let root = r.path();
    assert_eq!(run(root, &["--branch", "b", "--message", "one"]).code, 0);
    let first = git(root, &["rev-parse", "b"]);
    let again = run(root, &["--branch", "b", "--message", "again"]);
    assert_eq!(again.code, 0, "{}", again.err);
    assert_eq!(
        again.out,
        format!("{OPENCODE}: b unchanged at {first}, tagged opencode-v1.2.3\n")
    );
    put(root, "skills/rust-review/SKILL.md", "skill 2");
    git(root, &["commit", "-q", "-am", "two"]);
    let prior_tag = tagged_commit(root);
    assert_eq!(prior_tag, first);
    let moved = run(root, &["--branch", "b", "--message", "two"]);
    assert_eq!(moved.code, 1);
    assert!(
        moved.err.starts_with(&format!(
            "{OPENCODE}: tag opencode-v1.2.3 already names {prior_tag}, not "
        )),
        "{}",
        moved.err
    );
    assert_eq!(tagged_commit(root), prior_tag);
    assert_eq!(
        git(root, &["rev-parse", "b"]),
        first,
        "a tag that cannot be set leaves the branch where it was"
    );
}

#[test]
fn a_package_input_linked_outside_the_checkout_is_refused_and_one_inside_ships() {
    let r = repo("1.2.3");
    let root = r.path();
    std::os::unix::fs::symlink("SKILL.md", root.join("skills/rust-review/inside.md")).unwrap();
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "inside link"]);
    let ran = run(root, &["--branch", "b", "--message", "m"]);
    assert_eq!(ran.code, 0, "{}", ran.err);
    assert_eq!(
        git(root, &["show", "b:skills/rust-review/inside.md"]),
        "skill"
    );
    let first = git(root, &["rev-parse", "b"]);
    let outside = dir();
    put(outside.path(), "secret.md", "secret");
    let link = "skills/rust-review/outside.md";
    std::os::unix::fs::symlink(outside.path().join("secret.md"), root.join(link)).unwrap();
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "outside link"]);
    let ran = run(root, &["--branch", "b", "--message", "m"]);
    assert_eq!(ran.code, 1, "{}", ran.out);
    assert!(
        ran.err.contains(link) && ran.err.contains("outside the checkout"),
        "{}",
        ran.err
    );
    assert_eq!(git(root, &["rev-parse", "b"]), first);
    assert_eq!(tagged_commit(root), first);
}

#[test]
fn a_checkout_with_an_untracked_file_is_refused_before_any_branch_or_tag() {
    let r = repo("1.2.3");
    put(r.path(), "stray", "x");
    let ran = run(r.path(), &["--branch", "b", "--message", "m"]);
    assert_eq!(ran.code, 1);
    assert!(ran.err.contains("not clean"), "{}", ran.err);
    assert_eq!(git(r.path(), &["tag", "--list"]), "");
    assert_eq!(git(r.path(), &["branch", "--list", "b"]), "");
}

#[test]
fn a_manifest_without_a_version_is_refused_before_any_branch() {
    let r = repo("1.2.3");
    put(
        r.path(),
        ".release-please-manifest.json",
        "{\"other\":\"1\"}",
    );
    git(r.path(), &["commit", "-q", "-am", "no version"]);
    let ran = run(r.path(), &["--branch", "b", "--message", "m"]);
    assert_eq!(
        ran.err,
        format!("{OPENCODE}: .release-please-manifest.json names no version for \".\"\n")
    );
    assert_eq!(git(r.path(), &["branch", "--list", "b"]), "");
    put(r.path(), ".release-please-manifest.json", "{\".\":\"\"}");
    release_version(r.path()).unwrap_err();
}

#[test]
fn a_manifest_linked_outside_the_checkout_is_refused_before_any_branch() {
    let r = repo("1.2.3");
    let root = r.path();
    let outside = dir();
    put(outside.path(), "manifest.json", "{\".\":\"9.9.9\"}");
    let manifest = root.join(".release-please-manifest.json");
    fs::remove_file(&manifest).unwrap();
    std::os::unix::fs::symlink(outside.path().join("manifest.json"), &manifest).unwrap();
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "outside manifest"]);
    let ran = run(root, &["--branch", "b", "--message", "m"]);
    assert_eq!(ran.code, 1, "{}", ran.out);
    assert!(ran.err.contains("outside the checkout"), "{}", ran.err);
    assert_eq!(git(root, &["branch", "--list", "b"]), "");
    assert_eq!(git(root, &["tag", "--list"]), "");
}

#[test]
fn the_package_json_has_its_entries_and_no_dependencies_overrides_or_scripts() {
    let files: Vec<String> = [
        "bin/craft",
        "skills/a/SKILL.md",
        "content/x",
        "integrations/y",
        "skills/b/c",
    ]
    .iter()
    .map(|s| (*s).to_owned())
    .collect();
    let text = package_json(&files, "9.9.9").unwrap();
    assert_eq!(
        text,
        r#"{
  "name": "craft-opencode",
  "version": "9.9.9",
  "description": "craft: AI code review and code-quality skills for OpenCode 2.x.",
  "license": "MIT",
  "type": "module",
  "exports": {
    "./server": "./integrations/opencode/plugin/index.ts",
    "./tui": "./integrations/opencode/plugin/tui/tui.mjs"
  },
  "files": [
    "bin",
    "content",
    "integrations",
    "skills"
  ]
}
"#
    );
}

#[test]
fn the_laid_out_package_holds_what_the_binary_needs_to_take_it_as_its_root() {
    let into = dir();
    let out = lay(checkout(), into.path()).unwrap();
    let version = release_version(checkout()).unwrap();
    let pkg: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(out.join("package.json")).unwrap()).unwrap();
    assert_eq!(pkg["version"], version.as_str());
    assert_eq!(
        pkg["files"],
        serde_json::json!(["bin", "content", "integrations", "skills"])
    );
    assert!(
        fs::metadata(out.join("bin/craft"))
            .unwrap()
            .permissions()
            .mode()
            & 0o100
            != 0,
        "bin/craft stays executable"
    );
    // The binary's plugin_root_at: a manifest at the root or under integrations/claude-code; then the parts it reads.
    let manifest =
        fs::read_to_string(out.join("integrations/claude-code/.claude-plugin/plugin.json"))
            .unwrap();
    assert!(
        manifest.contains(&format!("\"version\": \"{version}\"")),
        "{manifest}"
    );
    for f in [
        "integrations/claude-code/agents/rust-reviewer.md",
        "skills/review-rules/SKILL.md",
        "integrations/opencode/plugin/index.ts",
    ] {
        assert!(out.join(f).is_file(), "{f}");
    }
    for skill in ["codex-review", "codex-triage", "codex-audit"] {
        assert!(!out.join("skills").join(skill).exists(), "{skill}");
    }
    for f in scripts_named(checkout(), &package_files(checkout()).unwrap()).unwrap() {
        assert!(out.join(&f).is_file(), "{f}");
    }
}

#[test]
fn the_lib_scripts_a_markdown_file_names_are_read_and_other_files_ignored() {
    let d = dir();
    put(
        d.path(),
        "s/SKILL.md",
        "run `node integrations/shared/a.mjs` then integrations/shared/b-c.mjs and integrations/shared/a.mjs, not xintegrations/shared/x.mjsx",
    );
    put(d.path(), "s/x.json", "\"integrations/shared/z.mjs\"");
    let files = ["s/SKILL.md".to_owned(), "s/x.json".to_owned()];
    assert_eq!(
        scripts_named(d.path(), &files).unwrap(),
        ["integrations/shared/a.mjs", "integrations/shared/b-c.mjs"]
    );
}
