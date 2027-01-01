//! `--lay` takes only an absent destination or an empty directory: anything that holds content, a package laid before
//! included, is refused by its path and left as it was.

use std::fs;
use std::path::Path;

use crate::materialize::output_tests::{empty, foreign, occupied};
use crate::materialize::{opencode, run_claude_code, run_opencode};
use crate::plugins::{DEVELOPER, REVIEW};
use crate::scratch::{self, Ran, dir, put};

type Run = fn(&Path, &[&str]) -> Ran;

fn claude(root: &Path, args: &[&str]) -> Ran {
    scratch::run(run_claude_code, root, args)
}

fn open(root: &Path, args: &[&str]) -> Ran {
    scratch::run(run_opencode, root, args)
}

/// Both hosts, each with a checkout of its own: the host's name, a checkout, and how to run its layout.
fn hosts() -> [(&'static str, tempfile::TempDir, Run); 2] {
    [
        ("claude-code", super::repo(), claude as Run),
        ("opencode", opencode::tests::repo("1.2.3"), open),
    ]
}

/// Every layout, as [`hosts`] gives them: both hosts' and, on each, the two plugins' trees.
fn layouts() -> impl Iterator<Item = (&'static str, tempfile::TempDir, Run)> {
    let review: Run = |root, args| claude(root, &[args, &["--plugin", "review"]].concat());
    let developer: Run = |root, args| claude(root, &[args, &["--plugin", "developer"]].concat());
    let open_review: Run = |root, args| open(root, &[args, &["--plugin", "review"]].concat());
    let open_developer: Run = |root, args| open(root, &[args, &["--plugin", "developer"]].concat());
    hosts().into_iter().chain([
        (REVIEW, super::plugins::marked(), review),
        (DEVELOPER, super::plugins::marked(), developer),
        (REVIEW, opencode::plugin_tests::marked(), open_review),
        (DEVELOPER, opencode::plugin_tests::marked(), open_developer),
    ])
}

/// The layout `run` makes, laid elsewhere and moved to `package`.
fn own_layout(root: &Path, host: &str, run: Run, package: &Path) {
    let elsewhere = dir();
    let ran = run(root, &["--lay", elsewhere.path().to_str().unwrap()]);
    assert_eq!(ran.code, 0, "{}", ran.err);
    fs::remove_dir(package).unwrap();
    fs::rename(elsewhere.path().join(host), package).unwrap();
}

#[test]
fn an_unrelated_directory_is_refused() {
    for (host, root, run) in layouts() {
        foreign(root.path(), host, run, |p| {
            put(p, "sentinel", "uncommitted work");
        });
    }
}

#[test]
fn a_previous_layout_of_the_same_host_is_refused() {
    for (host, root, run) in layouts() {
        foreign(root.path(), host, run, |p| {
            own_layout(root.path(), host, run, p);
        });
    }
}

#[test]
fn a_directory_holding_only_a_git_checkout_is_refused() {
    for (host, root, run) in layouts() {
        foreign(root.path(), host, run, |p| {
            put(p, ".git/HEAD", "ref: refs/heads/main\n");
        });
        // A worktree, whose .git is a file.
        foreign(root.path(), host, run, |p| {
            put(p, ".git", "gitdir: /elsewhere/.git/worktrees/x\n");
        });
    }
}

#[test]
fn another_checkouts_delivery_is_refused() {
    for (host, root, run) in hosts() {
        // A second checkout of the same project: its integrations/<host> holds the delivery and its work.
        let other = if host == "opencode" {
            opencode::tests::repo("1.2.3")
        } else {
            super::repo()
        };
        put(
            &other.path().join("integrations").join(host),
            "uncommitted.md",
            "work",
        );
        let into = other.path().join("integrations");
        occupied(run, root.path(), other.path(), &into, host);
    }
}

#[test]
fn an_empty_directory_is_taken() {
    empty(
        super::repo().path(),
        "claude-code",
        ".claude-plugin/plugin.json",
        claude,
    );
    empty(
        opencode::tests::repo("1.2.3").path(),
        "opencode",
        "package.json",
        open,
    );
}
