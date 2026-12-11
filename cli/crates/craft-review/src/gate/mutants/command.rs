//! The cargo commands the worker runs over the checkout's copy (realm @nick/craft, node #653):
//! started from the copy's private directory, beside the copy, with every path they need absolute,
//! so the reviewed checkout's own cargo config (an `[alias] mutants`) cannot redirect them, as it
//! would from the checkout; in the dev shell of the checkout's flake, named by its absolute path,
//! when the gate's cargo ran in it. None of the variables that locate a repository, which a hook
//! git runs sets to the checkout's own, reaches them, nor so the tests cargo-mutants runs in the
//! copy. The run's listing of the change's mutants, its reading of the workspace's targets and each
//! cargo-mutants run alike — save that the reading of the targets starts in the copy's workspace,
//! as cargo-mutants starts its own cargo calls there: cargo finds its config from where it starts,
//! not from `--manifest-path`, and the copy's own config (a registry its manifests name) is what
//! that reading needs, while a built-in `metadata` is no command an alias can stand in for.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::worker::{DIFF, Request};

/// A path made absolute: the commands start elsewhere than where a relative one was named from.
pub(super) fn whole(p: &Path) -> String {
    std::path::absolute(p)
        .unwrap_or_else(|_| p.to_owned())
        .display()
        .to_string()
}

/// The command that runs cargo with `args` over the copy at `tree`, and the program it starts.
pub(super) fn cargo(req: &Request, tree: &Path, args: &[String]) -> (String, Command) {
    let top = whole(&req.top);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let (program, all): (&str, Vec<&str>) = if req.inside {
        (
            &req.nix,
            super::super::devshell::inside_of(&top, &req.cargo, &args),
        )
    } else {
        (&req.cargo, args)
    };
    let beside = tree.parent().unwrap_or(tree);
    let mut cmd = Command::new(program);
    // Its builds in the copy's own directory, removed with it: a target directory the caller's
    // environment or cargo config names — the checkout's own among them — is not written over
    // with mutated builds.
    cmd.args(&all)
        .current_dir(beside)
        .env("CARGO_TERM_COLOR", "never")
        .env("CARGO_TARGET_DIR", whole(&beside.join("target")));
    for var in crate::sources::REPO_VARS {
        cmd.env_remove(var);
    }
    // Nor does a git started here or in the copy — the dev shell's hook, a test — look for a
    // repository above them (realm @nick/craft, node #936): a ceiling that cannot be named was
    // already refused when the copy was made a repository.
    if let Ok(ceiling) = super::tree::ceiling(tree) {
        cmd.env(super::tree::CEILING, ceiling);
    }
    (program.to_owned(), cmd)
}

/// The workspace's root in the copy.
pub(super) fn workspace(req: &Request, tree: &Path) -> PathBuf {
    tree.join(&req.workspace)
}

/// `cargo mutants` over the change in the copy, its diff in `dir`, writing under `out`, `then`
/// after the arguments every run takes: `--in-place` in the run's own copy, in the source order.
pub(super) fn mutants(
    req: &Request,
    (dir, tree, out): (&Path, &Path, &Path),
    then: &[String],
) -> (String, Command) {
    let mut args: Vec<String> = [
        "mutants",
        "--in-diff",
        &whole(&dir.join(DIFF)),
        "-o",
        &whole(out),
        "-d",
        &whole(&workspace(req, tree)),
        "--in-place",
        "--no-shuffle",
        "--colors",
        "never",
    ]
    .map(String::from)
    .to_vec();
    args.extend(then.iter().cloned());
    cargo(req, tree, &args)
}

/// `cargo mutants --list --json` over the change in the copy: the mutants it finds, untested.
pub(super) fn list(req: &Request, dir: &Path, tree: &Path) -> (String, Command) {
    let args = [
        "mutants",
        "--list",
        "--json",
        "--in-diff",
        &whole(&dir.join(DIFF)),
        "-d",
        &whole(&workspace(req, tree)),
        "--colors",
        "never",
    ]
    .map(String::from);
    cargo(req, tree, &args)
}

/// `cargo metadata` of the copy's workspace, its own packages alone: their targets.
pub(super) fn metadata(req: &Request, tree: &Path) -> (String, Command) {
    let manifest = whole(&workspace(req, tree).join("Cargo.toml"));
    let args = [
        "metadata",
        "--no-deps",
        "--format-version",
        "1",
        "--manifest-path",
        &manifest,
    ]
    .map(String::from);
    let (program, mut cmd) = cargo(req, tree, &args);
    cmd.current_dir(workspace(req, tree));
    (program, cmd)
}

#[cfg(test)]
mod tests;
