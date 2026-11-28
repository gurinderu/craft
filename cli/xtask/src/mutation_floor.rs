//! `cargo xtask check-mutation-floor [--base <ref>]`: the mutation floor may only rise. integrations/shared/mutation-floor.json
//! holds the score below which the weekly Stryker run turns red (`break`) and what that score is measured over
//! (`mutate`); lowering either would hide the very drop the run exists to show (realm @nick/craft, #146). The same
//! ratchet as integrations/shared/dup-ceiling.json, pointing the other way: CI's `test` job compares the file with the
//! PR's base on every pull request. Two more ways to lower the real floor with the number unchanged are closed: a
//! narrower `mutate` (an include dropped, an exclusion added) fails against the base — compared as sets, sound
//! because the file's form puts every exclusion after every include ([`floor::parse`]) — and a Stryker config whose
//! `mutate` or `thresholds.break` is not the file's, or that sets `ignorePatterns` or `files`, fails at head
//! ([`config`]). Without `--base` only the file's form and the config's use of it are checked.

use std::io::{self, Write};
use std::path::Path;
use std::process::Command;

use crate::cli::{FAILED, PASSED, USAGE};
use crate::js;

mod config;
mod floor;
mod node;

pub const NAME: &str = "check-mutation-floor";

/// The base named on the command line: `None` without `--base`; `--base` with no ref after it is the empty ref,
/// which fails as an unknown commit, not as an absent flag (realm @nick/craft, #172).
fn base(args: &[String]) -> Result<Option<&str>, String> {
    match args {
        [] => Ok(None),
        [flag] if flag == "--base" => Ok(Some("")),
        [flag, base] if flag == "--base" => Ok(Some(base)),
        _ => Err(format!(
            "unknown arguments {}; usage: cargo xtask {NAME} [--base <ref>]",
            args.join(" ")
        )),
    }
}

/// Runs git in `root`: whether it succeeded, and its stdout.
fn git(root: &Path, args: &[&str]) -> (bool, String) {
    match Command::new("git").args(args).current_dir(root).output() {
        Ok(o) => (
            o.status.success(),
            String::from_utf8_lossy(&o.stdout).into_owned(),
        ),
        Err(_) => (false, String::new()),
    }
}

/// The floor on `base`: `None` when the base has no floor file (the file is new), or the problem that stops the check.
/// A base from before the move into integrations/ holds it as lib/mutation-floor.json.
fn base_floor(root: &Path, base: &str) -> Result<Option<floor::Floor>, String> {
    if !git(
        root,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("{base}^{{commit}}"),
        ],
    )
    .0
    {
        return Err(format!(
            "the base {base} is not a commit in this repository — fetch it first"
        ));
    }
    let Some(file) = [floor::FILE, "lib/mutation-floor.json"]
        .into_iter()
        .find(|f| git(root, &["cat-file", "-e", &format!("{base}:{f}")]).0)
    else {
        return Ok(None);
    };
    let text = git(root, &["show", &format!("{base}:{file}")]).1;
    floor::parse(&text)
        .map(Some)
        .map_err(|e| format!("on the base {base}: {e}"))
}

/// Every problem, empty when the floor holds: `root`'s working tree holds the change, `base` the ref to compare with.
pub fn check(root: &Path, base: Option<&str>) -> Vec<String> {
    let head = match js::read(&root.join(floor::FILE)) {
        Ok(text) => floor::parse(&text),
        Err(e) => Err(format!("{}: {e}", floor::FILE)),
    };
    let head = match head {
        Ok(head) => head,
        Err(e) => return vec![e],
    };
    let mut problems = match config::load(root) {
        Ok(c) => config::problems(&c, &head),
        Err(e) => vec![e],
    };
    if let Some(base) = base {
        match base_floor(root, base) {
            Ok(b) => problems.extend(floor::problems(&head, b.as_ref())),
            Err(e) => problems.push(e),
        }
    }
    problems
}

pub fn run(
    root: &Path,
    args: &[String],
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> io::Result<u8> {
    let base = match base(args) {
        Ok(base) => base,
        Err(e) => {
            writeln!(err, "{NAME}: {e}")?;
            return Ok(USAGE);
        }
    };
    let problems = check(root, base);
    for p in &problems {
        writeln!(err, "FAIL {p}")?;
    }
    if !problems.is_empty() {
        return Ok(FAILED);
    }
    match base {
        None => writeln!(
            out,
            "{NAME}: {} applies the well-formed floor file (no --base given, nothing compared)",
            config::CONFIG
        )?,
        Some(b) => writeln!(
            out,
            "{NAME}: neither the floor nor what it is measured over falls against {b}"
        )?,
    }
    Ok(PASSED)
}

#[cfg(test)]
mod tests;
