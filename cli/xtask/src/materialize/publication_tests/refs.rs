//! The steps that read real refs: the fetch before the commit, and what each job refuses to push. git, tar and jq are
//! the machine's; only the plugin validator is replaced.
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::Command;

use super::super::opencode::PACKAGE_NAME;
use super::{body, workflow};
use crate::exe::write_executable;
use crate::scratch::{commit_all, dir, git, put};

const REVIEW: &str = "refs/heads/claude-code-review";
const DEVELOPER: &str = "refs/heads/claude-code-developer";
/// What the guard steps hand on under `craft-review`.
const TREES: &[(&str, &str)] = &[(
    "TREES",
    "craft-review=claude-code-review craft-developer=claude-code-developer",
)];
const PACKAGES: &[(&str, &str)] = &[("NAME", "craft-review"), ("TAG", "opencode-v1.2.3")];

/// `reference` of the repository `root` at a commit that holds `files` and, when `linked`, a symlink.
fn commit(root: &Path, reference: &str, files: &[(&str, &str)], linked: bool) {
    let tree = dir();
    for (rel, text) in files {
        put(tree.path(), rel, text);
    }
    if linked {
        symlink("absent", tree.path().join("link")).unwrap();
    }
    commit_all(tree.path());
    let from = tree.path().to_str().unwrap();
    git(root, &["fetch", "-q", from, &format!("+HEAD:{reference}")]);
}

/// The step `name` of the job of `plugin`, run in `root`: whether it passed, and what it said.
fn step(plugin: &str, name: &str, root: &Path, env: &[(&str, &str)]) -> (bool, String) {
    let runner = dir();
    write_executable(&runner.path().join("npx"), "#!/bin/sh\n").unwrap();
    let own = [runner.path().to_owned()];
    let path = std::env::var_os("PATH").unwrap();
    let ran = Command::new("bash")
        .args(["-e", "-c", &body(&workflow(plugin), name)])
        .current_dir(root)
        .env(
            "PATH",
            std::env::join_paths(own.into_iter().chain(std::env::split_paths(&path))).unwrap(),
        )
        .env("RUNNER_TEMP", runner.path())
        .env("REF", "v1.2.3")
        .envs(env.iter().copied())
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&ran.stdout).trim().to_owned();
    (ran.status.success(), said)
}

#[test]
fn a_published_head_is_fetched_and_a_branch_that_only_ends_in_its_name_is_not() {
    let (origin, checkout) = (dir(), dir());
    git(origin.path(), &["init", "-q", "--bare"]);
    commit(origin.path(), REVIEW, &[("a", "")], false);
    let near = "refs/heads/feat/claude-code-developer";
    commit(origin.path(), near, &[("b", "")], false);
    let root = checkout.path();
    git(root, &["init", "-q"]);
    let at = origin.path().to_str().unwrap();
    git(root, &["remote", "add", "origin", at]);
    assert_eq!(
        step("claude-code", "fetch the branch heads", root, TREES),
        (
            true,
            "no claude-code-developer yet: its first commit has no parent".to_owned()
        )
    );
    assert_eq!(
        git(
            root,
            &[
                "for-each-ref",
                "--format=%(objectname) %(refname)",
                "refs/heads"
            ]
        ),
        format!("{} {REVIEW}", git(origin.path(), &["rev-parse", REVIEW]))
    );
}

#[test]
fn claude_codes_two_plugins_are_pushed_only_under_their_names_at_the_tags_version() {
    let repo = dir();
    let root = repo.path();
    git(root, &["init", "-q"]);
    let holds = |reference, name, version, linked| {
        let json = format!("{{\"name\":\"{name}\",\"version\":\"{version}\"}}");
        let files = [(".claude-plugin/plugin.json", json.as_str())];
        commit(root, reference, &files, linked);
        step("claude-code", "validate the committed trees", root, TREES)
    };
    holds(REVIEW, "craft-review", "1.2.3", false);
    let sound = holds(DEVELOPER, "craft-developer", "1.2.3", false);
    assert_eq!(sound, (true, String::new()));
    let other = "::error::claude-code-developer does not hold craft-developer at 1.2.3";
    for (name, version, linked, said) in [
        ("craft-review", "1.2.3", false, other),
        ("craft-developer", "1.2.2", false, other),
        ("craft-developer", "1.2.3", true, "::error::symlinks"),
    ] {
        let (passed, why) = holds(DEVELOPER, name, version, linked);
        assert!(!passed && why.starts_with(said), "{name} {version}: {why}");
    }
}

#[test]
fn opencodes_commit_is_pushed_only_with_its_two_packages_and_nothing_beside_them() {
    let repo = dir();
    let root = repo.path();
    git(root, &["init", "-q"]);
    // The developer package's name and what else its package.json says, and the one file more in the tree.
    let holds = |name: &str, says: &str, more: &str, linked| {
        let package = |name: &str, says: &str| {
            format!("{{\"name\":\"{name}\",\"exports\":{{\"./server\":\"./a\"}}{says}}}")
        };
        let files = [
            ("craft-review/package.json", &*package(PACKAGE_NAME, "")),
            ("craft-review/a", ""),
            ("craft-developer/package.json", &*package(name, says)),
            ("craft-developer/b", ""),
            (more, ""),
        ];
        commit(root, "refs/tags/opencode-v1.2.3", &files, linked);
        step("opencode", "validate the committed tree", root, PACKAGES)
    };
    let (own, entry) = ("craft-opencode-developer", "craft-developer/a");
    assert_eq!(
        holds(own, "", entry, false),
        (true, "true\ntrue".to_owned())
    );
    for (name, says, more, linked, said) in [
        (
            PACKAGE_NAME,
            "",
            entry,
            false,
            "craft-developer holds the package 'craft-opencode', not craft-opencode-developer",
        ),
        (own, ",\"scripts\":{}", entry, false, "false"),
        (own, "", "craft-developer/c", false, "::error::no ./a"),
        (
            own,
            "",
            "package.json",
            false,
            "::error::the commit's root holds: craft-developer craft-review package.json",
        ),
        (
            own,
            "",
            entry,
            true,
            "::error::symlinks in the materialized tree:",
        ),
    ] {
        let (passed, why) = holds(name, says, more, linked);
        assert!(!passed && why.contains(said), "{said}: {why}");
    }
}
