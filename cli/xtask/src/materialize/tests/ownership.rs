//! `--lay` replaces only a directory it laid before for the same host, or an empty one: anything else at the
//! destination is refused by its path and left as it was.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

use crate::materialize::output_tests::{empty, foreign};
use crate::materialize::{claude_code, opencode, run_claude_code, run_opencode};
use crate::scratch::{self, Ran, dir, put};

fn claude(root: &Path, args: &[&str]) -> Ran {
    scratch::run(run_claude_code, root, args)
}

fn open(root: &Path, args: &[&str]) -> Ran {
    scratch::run(run_opencode, root, args)
}

/// An unrelated directory: someone's work, a clone with its history.
fn unrelated(package: &Path) {
    put(package, "sentinel", "uncommitted work");
    put(package, ".git/HEAD", "ref: refs/heads/main\n");
}

#[test]
fn claude_code_refuses_a_directory_it_did_not_lay() {
    let root = super::repo();
    foreign(root.path(), "claude-code", claude, unrelated);
    foreign(root.path(), "claude-code", claude, |p| {
        put(p, ".claude-plugin/plugin.json", "{\"name\":\"other\"}");
    });
    foreign(root.path(), "claude-code", claude, |p| {
        put(p, ".claude-plugin/plugin.json", "not json");
    });
    foreign(root.path(), "claude-code", claude, |p| {
        put(p, "package.json", "{\"name\":\"craft-opencode\"}");
    });
    // A manifest the layout never writes: a link, even to the right name.
    foreign(root.path(), "claude-code", claude, |p| {
        put(p, "real.json", "{\"name\":\"craft\"}");
        fs::create_dir(p.join(".claude-plugin")).unwrap();
        symlink("../real.json", p.join(".claude-plugin/plugin.json")).unwrap();
    });
}

#[test]
fn opencode_refuses_a_directory_it_did_not_lay() {
    let root = opencode::tests::repo("1.2.3");
    foreign(root.path(), "opencode", open, unrelated);
    // Some other Node project.
    foreign(root.path(), "opencode", open, |p| {
        put(p, "package.json", "{\"name\":\"other\"}");
    });
    foreign(root.path(), "opencode", open, |p| {
        put(p, ".claude-plugin/plugin.json", "{\"name\":\"craft\"}");
    });
}

#[test]
fn a_layout_of_the_other_host_is_refused_both_ways() {
    let root = opencode::tests::repo("1.2.3");
    for (laid, host, run) in [
        ("claude-code", "opencode", open as fn(&Path, &[&str]) -> Ran),
        ("opencode", "claude-code", claude),
    ] {
        foreign(root.path(), host, run, |package| {
            own_layout(root.path(), laid, package);
        });
    }
}

/// The host's own layout, laid elsewhere and moved to `package`.
fn own_layout(root: &Path, host: &str, package: &Path) {
    let elsewhere = dir();
    let made = if host == "opencode" {
        opencode::lay(root, elsewhere.path())
    } else {
        claude_code::lay(root, elsewhere.path())
    };
    fs::remove_dir(package).unwrap();
    fs::rename(made.unwrap(), package).unwrap();
}

#[test]
fn a_layout_holding_a_git_checkout_is_refused() {
    let root = opencode::tests::repo("1.2.3");
    for (host, run) in [
        ("opencode", open as fn(&Path, &[&str]) -> Ran),
        ("claude-code", claude),
    ] {
        // A clone of the release branch, and a worktree of it, whose .git is a file.
        foreign(root.path(), host, run, |package| {
            own_layout(root.path(), host, package);
            put(package, ".git/HEAD", "ref: refs/heads/opencode-plugin\n");
        });
        foreign(root.path(), host, run, |package| {
            own_layout(root.path(), host, package);
            put(package, ".git", "gitdir: /elsewhere/.git/worktrees/x\n");
        });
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
