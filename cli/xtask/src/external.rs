//! `cargo xtask match-external-findings --repo <owner/name> --pr <n> [--decisions <file>]`: a maintainer's tool. It
//! reads each PR's review comments and reviews through `gh`, the review runs from the run store (`~/.craft/runs`,
//! read by craft-store's reader), and prints per external finding its ranked candidate ledger rows — or, given a
//! decisions file, its bucket, the bucket counts and craft's confirmed Medium+ rows the reviewer never raised.
//! Matching a mechanism stays a judgment (realm @nick/craft, node #378): the decisions file carries it,
//! `{ "<pr>:<finding id>": { "matches": [{ "rec": "<run ts prefix>", "fp": "<ledger fp>", "reason": "…" }], "note": "…", "bucket": "<override>" } }`,
//! and a finding with no entry is one craft did not see.

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use craft_store::js::Js;

mod collate;
mod command;
mod fetch;
#[cfg(test)]
mod fixtures;
mod github;
mod matching;
mod options;
mod parse;
mod patterns;
mod pr;
mod process;
mod render;
mod runs;
mod text;

pub const NAME: &str = "match-external-findings";

/// What the command reaches outside itself; the tests replace each.
pub struct Deps<'a> {
    /// `gh` with an argument array (no shell), its stdout read as JSON.
    pub gh: &'a dyn Fn(&[String]) -> Result<Js, String>,
    /// `git remote -v` in a recorded project's checkout; why not when it is gone or the lookup failed.
    pub remotes_of: &'a dyn Fn(&str) -> Result<String, String>,
    /// The repository key the store files a checkout's runs under.
    pub repo_key: &'a dyn Fn(&str) -> String,
    /// The home whose `.craft/runs` is read when `--runs-dir` is not given.
    pub home: &'a dyn Fn() -> Option<PathBuf>,
}

fn gh(args: &[String]) -> Result<Js, String> {
    gh_with(&mut Command::new("gh"), args)
}

fn gh_with(cmd: &mut Command, args: &[String]) -> Result<Js, String> {
    let shown = args.join(" ");
    let ran = process::output(
        cmd.args(args).stderr(Stdio::piped()),
        Duration::from_secs(600),
        1 << 28,
    )
    .map_err(|e| format!("gh {shown}: {e}"))?;
    if !ran.status.success() {
        let why = String::from_utf8_lossy(&ran.stderr).trim().to_owned();
        return Err(format!(
            "gh {shown}: {}",
            if why.is_empty() {
                format!("exit {:?}", ran.status.code())
            } else {
                why
            }
        ));
    }
    craft_store::js::parse(&String::from_utf8_lossy(&ran.stdout))
        .map_err(|e| format!("gh {shown}: {e}"))
}

fn remotes_of(dir: &str) -> Result<String, String> {
    if !Path::new(dir).is_dir() {
        return Err("the checkout is gone".to_owned());
    }
    let ran = process::output(
        Command::new("git")
            .args(["-C", dir, "remote", "-v"])
            .stderr(Stdio::piped()),
        craft_store::git::BOUND,
        1 << 20,
    )
    .map_err(|e| format!("git remote -v: {e}"))?;
    if ran.status.success() {
        return Ok(String::from_utf8_lossy(&ran.stdout).into_owned());
    }
    let why = String::from_utf8_lossy(&ran.stderr).trim().to_owned();
    Err(format!(
        "git remote -v: {}",
        if why.is_empty() {
            format!("exit {:?}", ran.status.code())
        } else {
            why
        }
    ))
}

fn repo_key(dir: &str) -> String {
    craft_store::git::repo_key(Path::new(dir))
        .display()
        .to_string()
}

/// `cargo xtask match-external-findings`, over `gh`, git and the user's home.
pub fn run(
    _root: &Path,
    argv: &[String],
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> io::Result<u8> {
    let deps = Deps {
        gh: &gh,
        remotes_of: &remotes_of,
        repo_key: &repo_key,
        home: &craft_store::read::home,
    };
    command::run(argv, &deps, out, err)
}
