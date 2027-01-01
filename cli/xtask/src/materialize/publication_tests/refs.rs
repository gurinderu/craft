//! The steps that read real refs: the fetch before the commit, and what each job refuses to push. git, tar and jq are
//! the machine's; only the plugin validator is replaced.
use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::Command;

use super::super::opencode::PACKAGE_NAME;
use super::{GUARD, MANIFEST, body, workflow};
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

const CODEX: &[(&str, &str)] = &[("BRANCH", "codex-plugin"), ("TAG", "codex-v1.2.3")];

fn manifest(name: &str, version: &str) -> String {
    format!("{{\"name\":\"{name}\",\"version\":\"{version}\"}}")
}

#[test]
fn codexs_guard_takes_a_release_tag_on_origin_at_this_commit_and_at_its_version() {
    let (repo, handed) = (dir(), dir());
    let root = repo.path();
    let handed = handed.path().join("env");
    // `tag` set at a new commit of this manifest, in a repository that is its own origin; the guard asked for `REF`.
    let guard = |name, version, tag: &str, reference| {
        put(root, MANIFEST, &manifest(name, version));
        commit_all(root);
        git(root, &["config", "remote.origin.url", "."]);
        git(root, &["tag", "-f", tag]);
        fs::write(&handed, "").unwrap();
        let env = [("REF", reference), ("GITHUB_ENV", handed.to_str().unwrap())];
        let (passed, said) = step("codex", GUARD, root, &env);
        (
            passed,
            [said, fs::read_to_string(&handed).unwrap()].concat(),
        )
    };
    let two = "NAME=craft-review\nTAG=codex-v1.2.3\n".to_owned();
    assert_eq!(
        guard("craft-review", "1.2.3", "v1.2.3", "v1.2.3"),
        (true, two)
    );
    let none = "tag 'v1.2.3' names the plugin 'craft': nothing to publish for Codex".to_owned();
    assert_eq!(guard("craft", "1.2.3", "v1.2.3", "v1.2.3"), (true, none));
    let other = "::error::tag 'v1.2.3' carries plugin.json version '1.2.2', not '1.2.3'";
    for (version, tag, reference, why) in [
        ("1.2.2", "v1.2.3", "v1.2.3", other),
        (
            "1.2.3",
            "v1.2.3-rc",
            "v1.2.3-rc",
            "::error::ref 'v1.2.3-rc' is not",
        ),
        (
            "1.2.3",
            "v1.2.3",
            "v1.2.4",
            "::error::no tag 'v1.2.4' on origin",
        ),
        ("1.2.3 ", "later", "v1.2.3", "::error::tag 'v1.2.3' ("),
    ] {
        let (passed, said) = guard("craft-review", version, tag, reference);
        assert!(!passed && said.starts_with(why), "{why}: {said}");
    }
}

#[test]
fn codexs_published_head_and_tag_are_fetched_and_a_head_newer_than_the_tag_is_refused() {
    let (origin, checkout) = (dir(), dir());
    let (from, root) = (origin.path(), checkout.path());
    git(from, &["init", "-q", "--bare"]);
    git(root, &["init", "-q"]);
    let at = |url| git(root, &["config", "remote.origin.url", url]);
    at(from.to_str().unwrap());
    let fetch = || step("codex", "fetch the branch head and the tag", root, CODEX);
    commit(from, "refs/heads/feat/codex-plugin", &[("b", "")], false);
    let none = "no codex-plugin yet: its first commit has no parent";
    assert_eq!(fetch(), (true, none.to_owned()));
    git(from, &["update-ref", "-d", "refs/heads/feat/codex-plugin"]);
    let head = |version| {
        let says = manifest("craft-review", version);
        let files = [("craft-review/.codex-plugin/plugin.json", &*says)];
        commit(from, "refs/heads/codex-plugin", &files, false);
    };
    head("1.2.2");
    commit(from, "refs/tags/codex-v1.2.3", &[("a", "")], false);
    assert_eq!(fetch(), (true, String::new()));
    assert_eq!(git(root, &["show-ref"]), git(from, &["show-ref"]));
    git(root, &["update-ref", "-d", "refs/heads/codex-plugin"]);
    head("1.10.0");
    let newer =
        "::error::codex-plugin is already at 1.10.0, newer than codex-v1.2.3: nothing is published";
    assert_eq!(fetch(), (false, newer.to_owned()));
    // A remote that cannot be asked is not one with no branch.
    at("absent");
    assert_eq!(fetch(), (false, String::new()));
}

#[test]
fn codexs_commit_is_pushed_only_with_its_two_plugins_under_their_names_at_the_tags_version() {
    let repo = dir();
    let root = repo.path();
    git(root, &["init", "-q"]);
    // The `<name> <version>` of each manifest, and the one file more in the tree.
    let holds = |plugins: [&str; 2], more, linked| {
        let [review, developer] = plugins.map(|says| {
            let (name, version) = says.split_once(' ').unwrap();
            manifest(name, version)
        });
        let files = [
            ("craft-review/.codex-plugin/plugin.json", &*review),
            ("craft-developer/.codex-plugin/plugin.json", &*developer),
            (more, ""),
        ];
        commit(root, "refs/tags/codex-v1.2.3", &files, linked);
        step("codex", "validate the committed tree", root, CODEX)
    };
    let (own, more) = (
        ["craft-review 1.2.3", "craft-developer 1.2.3"],
        "craft-review/a",
    );
    assert_eq!(holds(own, more, false), (true, String::new()));
    let refused = |(passed, said): (bool, String), why: &str| {
        assert!(!passed && said.contains(why), "{why}: {said}");
    };
    refused(holds(own, more, true), "link\n::error::not a regular file");
    refused(
        holds(own, "a", false),
        "::error::the commit's root holds: a craft-developer craft-review",
    );
    for (at, says) in [
        (0, "craft 1.2.3"),
        (0, "craft-review 1.2.2"),
        (1, "craft-review 1.2.3"),
        (1, "craft-developer 1.2.2"),
    ] {
        let mut plugins = own;
        plugins[at] = says;
        let why = format!("says '{says}', not '{}'", own[at]);
        refused(holds(plugins, more, false), &why);
    }
}
