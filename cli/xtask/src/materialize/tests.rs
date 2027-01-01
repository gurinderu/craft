use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;

use super::claude_code::lay as lay_claude_code;
use super::{Ask, CLAUDE_CODE, CODEX, OPENCODE, ask, run_claude_code};
use crate::scratch::{self, Ran, dir, git, put};

mod entry;
mod ownership;
pub(super) mod plugins;
mod release;

/// A repository whose delivery reaches shared directories through symlinks, as integrations/claude-code does.
fn repo() -> tempfile::TempDir {
    let d = dir();
    let root = d.path();
    put(root, "skills/a/SKILL.md", "body");
    put(root, "skills/craft/SKILL.md", "switch");
    put(root, "skills/craft/claude-code.md", "claude code body");
    put(root, "skills/craft/codex.md", "codex body");
    put(root, "integrations/shared/hook.mjs", "// hook");
    fs::set_permissions(
        root.join("integrations/shared/hook.mjs"),
        fs::Permissions::from_mode(0o755),
    )
    .unwrap();
    put(root, "README.md", "readme");
    put(root, ".gitattributes", super::output_tests::RULE);
    put(
        root,
        "integrations/claude-code/.claude-plugin/plugin.json",
        "{\"name\":\"craft\",\"version\":\"1.0.0\"}",
    );
    put(
        root,
        "integrations/claude-code/src/review.js",
        "// authored, ships built",
    );
    let delivery = root.join("integrations/claude-code");
    symlink("../../skills", delivery.join("skills")).unwrap();
    fs::create_dir_all(delivery.join("integrations")).unwrap();
    symlink("../../shared", delivery.join("integrations/shared")).unwrap();
    symlink("../../README.md", delivery.join("README.md")).unwrap();
    git(root, &["init", "-q", "-b", "main"]);
    // The identity the release job sets, in the repository the tool commits in.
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
    scratch::run(run_claude_code, root, args)
}

#[test]
fn lay_can_retry_after_a_copy_fails() {
    super::output_tests::retry(repo().path(), "claude-code", "README.md", "README.md", run);
}

#[test]
fn lay_makes_a_new_package_directory() {
    super::output_tests::fresh(
        repo().path(),
        "claude-code",
        ".claude-plugin/plugin.json",
        run,
    );
}

#[test]
fn lay_refuses_a_package_directory_that_is_a_link() {
    super::output_tests::linked(repo().path(), "claude-code", run);
}

#[test]
fn lay_refuses_linked_and_overlapping_output() {
    super::output_tests::overlap(repo().path(), "claude-code", run);
}

#[test]
fn the_copy_holds_real_directories_and_files_where_the_delivery_has_symlinks() {
    let r = repo();
    let into = dir();
    let copy = lay_claude_code(r.path(), into.path()).unwrap();
    for name in ["skills", "integrations/shared", "README.md"] {
        assert!(
            !fs::symlink_metadata(copy.join(name))
                .unwrap()
                .file_type()
                .is_symlink(),
            "{name}"
        );
    }
    assert_eq!(
        fs::read_to_string(copy.join("skills/a/SKILL.md")).unwrap(),
        "body"
    );
    assert!(!copy.join("src").exists(), "the authored engines stay out");
}

#[test]
fn the_branchs_commit_holds_the_delivery_with_no_symlink_and_keeps_the_executable_bit() {
    let r = repo();
    let root = r.path();
    let ran = run(
        root,
        &["--branch", "claude-code-plugin", "--message", "v1.0.0"],
    );
    assert_eq!(ran.code, 0, "{}", ran.err);
    let head = git(root, &["rev-parse", "claude-code-plugin"]);
    assert_eq!(
        ran.out,
        format!("{CLAUDE_CODE}: claude-code-plugin at {head}\n")
    );
    let tree = git(root, &["ls-tree", "-r", "claude-code-plugin"]);
    let mut paths: Vec<&str> = tree.lines().filter_map(|l| l.split('\t').nth(1)).collect();
    paths.sort_unstable();
    assert_eq!(
        paths,
        [
            ".claude-plugin/plugin.json",
            ".gitattributes",
            "README.md",
            "integrations/shared/hook.mjs",
            "skills/a/SKILL.md",
            "skills/craft/SKILL.md"
        ]
    );
    assert!(
        tree.lines().all(|l| !l.starts_with("120000")),
        "no symlink in the tree"
    );
    assert!(
        tree.lines()
            .any(|l| l.starts_with("100755") && l.ends_with("integrations/shared/hook.mjs"))
    );
    assert!(
        tree.lines()
            .any(|l| l.starts_with("100644") && l.ends_with("skills/a/SKILL.md"))
    );
    assert_eq!(
        git(root, &["show", "claude-code-plugin:skills/a/SKILL.md"]),
        "body"
    );
    assert_eq!(
        git(root, &["log", "-1", "--format=%B", "claude-code-plugin"]),
        "v1.0.0"
    );
    assert_eq!(
        git(root, &["rev-parse", "--abbrev-ref", "HEAD"]),
        "main",
        "the checkout stays on its branch"
    );
    assert_eq!(
        git(root, &["status", "--porcelain"]),
        "",
        "the checkout's index and files are untouched"
    );
}

#[test]
fn the_next_release_is_a_child_of_the_branch_head_and_an_unchanged_tree_commits_nothing() {
    let r = repo();
    let root = r.path();
    assert_eq!(run(root, &["--branch", "b", "--message", "one"]).code, 0);
    let first = git(root, &["rev-parse", "b"]);
    let same = run(root, &["--branch", "b", "--message", "again"]);
    assert_eq!(same.code, 0, "{}", same.err);
    assert_eq!(same.out, format!("{CLAUDE_CODE}: b unchanged at {first}\n"));
    assert_eq!(git(root, &["rev-parse", "b"]), first);
    put(root, "skills/a/SKILL.md", "body 2");
    git(root, &["commit", "-q", "-am", "two"]);
    let next = run(root, &["--branch", "b", "--message", "two"]);
    assert_eq!(next.code, 0, "{}", next.err);
    assert_eq!(
        git(root, &["rev-parse", "b^"]),
        first,
        "the earlier release stays reachable"
    );
    assert_eq!(git(root, &["show", "b:skills/a/SKILL.md"]), "body 2");
}

#[test]
fn a_checkout_with_an_untracked_or_ignored_file_is_refused() {
    for (rel, ignore) in [("skills/a/stray.md", false), ("target/out", true)] {
        let r = repo();
        let root = r.path();
        if ignore {
            put(root, ".gitignore", "target/\n");
            git(root, &["add", ".gitignore"]);
            git(root, &["commit", "-q", "-m", "ignore"]);
        }
        put(root, rel, "x");
        let ran = run(root, &["--branch", "b", "--message", "m"]);
        assert_eq!(ran.code, 1);
        assert!(
            ran.err.starts_with(&format!(
                "{CLAUDE_CODE}: the checkout is not clean, refusing to materialize it:\n"
            )),
            "{}",
            ran.err
        );
        assert!(
            ran.err.contains(rel.split('/').next_back().unwrap()) || ran.err.contains("target/"),
            "{}",
            ran.err
        );
        assert_eq!(git(root, &["branch", "--list", "b"]), "", "no branch made");
    }
}

#[test]
fn a_bad_branch_name_fails_with_one_line() {
    let r = repo();
    let ran = run(r.path(), &["--branch", "a..b", "--message", "m"]);
    assert_eq!(ran.code, 1);
    assert!(
        ran.err.starts_with(&format!(
            "{CLAUDE_CODE}: git check-ref-format refs/heads/a..b: "
        )),
        "{}",
        ran.err
    );
    assert_eq!(ran.err.lines().count(), 1, "{}", ran.err);
}

#[test]
fn the_arguments_are_both_required_or_lay_alone() {
    let a = |v: &[&str]| ask(&v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>(), "t");
    assert_eq!(
        a(&["--branch", "b", "--message", "m"]),
        Ok(Ask::Commit {
            branch: "b".into(),
            message: "m".into()
        })
    );
    assert_eq!(a(&["--message", "m", "--branch", "b"]).map(|_| ()), Ok(()));
    assert_eq!(a(&["--lay", "d"]), Ok(Ask::Lay("d".into())));
    for bad in [
        &[][..],
        &["--branch", "b"],
        &["--message", "m"],
        &["--branch", "", "--message", "m"],
        &["--ref", "b", "--message", "m"],
        &["--branch", "b", "--message"],
        &["--lay", "d", "--branch", "b", "--message", "m"],
        &["--lay", ""],
    ] {
        let err = a(bad).unwrap_err();
        assert!(
            err.starts_with("usage: t --branch <name> --message <text>"),
            "{bad:?}: {err}"
        );
    }
    let r = repo();
    let ran = run(r.path(), &["--branch", "b"]);
    assert_eq!(ran.code, 1);
    assert!(
        ran.err.starts_with(&format!("{CLAUDE_CODE}: usage: ")),
        "{}",
        ran.err
    );
}

#[test]
fn each_commands_usage_says_what_plugin_takes_in_each_form() {
    let (each, both) = ("--plugin review|developer", "--plugin both");
    for (name, commit, lay) in [
        (CLAUDE_CODE, format!("[{each}]"), format!("[{each}]")),
        (CODEX, both.to_owned(), each.to_owned()),
        (OPENCODE, format!("[{both}]"), format!("[{each}]")),
    ] {
        assert_eq!(
            ask(&[], name),
            Err(format!(
                "usage: {name} --branch <name> --message <text> {commit}   (or {name} --lay <dir> {lay})"
            ))
        );
    }
}

#[test]
fn lay_prints_the_copys_root_and_commits_nothing() {
    let r = repo();
    let into = dir();
    let ran = run(r.path(), &["--lay", into.path().to_str().unwrap()]);
    assert_eq!(ran.code, 0, "{}", ran.err);
    let copy = into.path().join("claude-code");
    assert_eq!(ran.out, format!("{}\n", copy.display()));
    assert!(copy.join("skills/a/SKILL.md").is_file());
    assert_eq!(git(r.path(), &["branch", "--list"]), "* main");
}

#[test]
fn the_marketplace_entry_installs_the_release_branch_over_https_and_leaves_the_version_to_plugin_json()
 {
    let here = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
    let json = |rel: &str| -> serde_json::Value {
        serde_json::from_str(&fs::read_to_string(here.join(rel)).unwrap()).unwrap()
    };
    let market = json(".claude-plugin/marketplace.json");
    let entry = market["plugins"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "craft")
        .unwrap();
    let job = fs::read_to_string(here.join(".github/workflows/claude-code-plugin.yml")).unwrap();
    let branch = job
        .lines()
        .find_map(|l| l.strip_prefix("      BRANCH: "))
        .unwrap();
    // A `url` source over HTTPS, since a `github` source tries SSH first, which a consumer without a GitHub key
    // fails; its ref is the branch the release job pushes, so the entry and the job cannot drift apart.
    assert_eq!(
        entry["source"],
        serde_json::json!({ "source": "url", "url": "https://github.com/gurinderu/craft.git", "ref": branch })
    );
    let plugin = json("integrations/claude-code/.claude-plugin/plugin.json");
    assert_eq!(
        plugin["version"], market["version"],
        "release-please moves the two together"
    );
    // An entry version would be read before the plugin's own: an update between the release commit and the job's
    // push could then cache the previous release under the new version.
    assert!(entry.get("version").is_none());
}
