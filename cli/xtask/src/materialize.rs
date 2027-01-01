//! The symlink-free deliveries a release commits on branches of their own (realm @nick/craft, node #515):
//! - `cargo xtask materialize-claude-code --branch <name> --message <text>` — integrations/claude-code with every
//!   link dereferenced, as the whole tree of the next commit of `<name>` (.github/workflows/claude-code-plugin.yml);
//! - `cargo xtask materialize-opencode --branch <name> --message <text>` — the OpenCode 2.x package, committed the
//!   same way and tagged `opencode-v<version>` (.github/workflows/opencode-plugin.yml).
//!
//! Each runs in a clean checkout of a ref and prints the commit; a tree equal to the branch head's commits nothing.
//! Pushing is the caller's. `--lay <dir>` only lays the tree out under `<dir>` and prints its root: what the plugin
//! validator and the tests that run the packages read; `--lay <dir> --plugin review|developer` lays one of the two
//! plugins the delivery splits into ([`claude_code`], [`opencode`]), and
//! `cargo xtask materialize-codex --lay <dir> --plugin review|developer` one of Codex's two ([`codex`]).
//!
//! With `--branch`, Claude Code's `--plugin review|developer` commits one of them, its tree at the root, since a
//! marketplace's `url` source ignores a path (realm @nick/craft, node #960); Codex's and OpenCode's `--plugin both`
//! commits the two at once as the directories `craft-review` and `craft-developer`, tagged with the version both carry.
//! Before the rename to `craft-review` these are refused ([`publishable`]). The release jobs above and Codex's
//! (.github/workflows/codex-plugin.yml) make them once the tag's manifest has that name, so no release has yet.
//!
//! Every tree holds the checkout's `.gitattributes` at its own root ([`output`]).
//!
//! The package child of `--lay <dir>` stays outside the checkout and must be absent or an empty directory: anything
//! else there, a package laid before included, is refused untouched.

use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::plugins::{REVIEW, WHOLE};
use crate::skills::{MANIFEST, inventory};

mod claude_code;
mod codex;
mod commit;
mod inputs;
mod opencode;
mod output;
mod split;

pub use opencode::host_entries as opencode_entries;
pub use opencode::{SKIPPED_SKILLS, host_markdown, scripts_named};
#[cfg(test)]
pub use opencode::{own_skills as opencode_own_skills, package_files as opencode_package_files};

pub const CLAUDE_CODE: &str = "materialize-claude-code";
pub const CODEX: &str = "materialize-codex";
pub const OPENCODE: &str = "materialize-opencode";

/// What the command line asks for.
#[derive(Debug, PartialEq, Eq)]
enum Ask {
    Commit { branch: String, message: String },
    Lay(PathBuf),
}

/// The usage line of the command `name`, with what its `--plugin` takes in each form.
fn usage(name: &str) -> String {
    let (commit, lay) = match name {
        CODEX => ("--plugin both", "--plugin review|developer"),
        OPENCODE => ("[--plugin both]", "[--plugin review|developer]"),
        _ => ("[--plugin review|developer]", "[--plugin review|developer]"),
    };
    format!(
        "usage: {name} --branch <name> --message <text> {commit}   (or {name} --lay <dir> {lay})"
    )
}

/// `--branch <name> --message <text>`, both given and not empty, or `--lay <dir>` alone.
fn ask(argv: &[String], name: &str) -> Result<Ask, String> {
    let usage = || usage(name);
    let (mut branch, mut message, mut lay) = (None, None, None);
    for pair in argv.chunks(2) {
        let [k, v] = pair else { return Err(usage()) };
        if v.is_empty() {
            return Err(usage());
        }
        match k.as_str() {
            "--branch" => branch = Some(v.clone()),
            "--message" => message = Some(v.clone()),
            "--lay" => lay = Some(PathBuf::from(v)),
            _ => return Err(usage()),
        }
    }
    match (branch, message, lay) {
        (Some(branch), Some(message), None) => Ok(Ask::Commit { branch, message }),
        (None, None, Some(dir)) => Ok(Ask::Lay(dir)),
        _ => Err(usage()),
    }
}

/// `cargo xtask materialize-claude-code`.
pub fn run_claude_code(
    root: &Path,
    argv: &[String],
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> io::Result<u8> {
    let done = claude_code::asked(argv)
        .and_then(|asked| run(root, CLAUDE_CODE, asked, Some(claude_code::lay), None));
    said(CLAUDE_CODE, done, out, err)
}

/// `cargo xtask materialize-codex`.
pub fn run_codex(
    root: &Path,
    argv: &[String],
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> io::Result<u8> {
    let done = codex::asked(argv).and_then(|asked| run(root, CODEX, asked, None, Some(codex::tag)));
    said(CODEX, done, out, err)
}

/// `cargo xtask materialize-opencode`.
pub fn run_opencode(
    root: &Path,
    argv: &[String],
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> io::Result<u8> {
    let done = opencode::asked(argv).and_then(|asked| {
        run(
            root,
            OPENCODE,
            asked,
            Some(opencode::lay),
            Some(opencode::tag),
        )
    });
    said(OPENCODE, done, out, err)
}

/// The tag of a commit of the checkout at a root, given whether it holds the two plugins.
type Tag = fn(&Path, bool) -> Result<String, String>;

/// What the command `name` is asked — the layout its `--plugin` names and the other options — done with that layout, or
/// with the `whole` delivery's on a host that has one; the line that says it.
fn run(
    root: &Path,
    name: &str,
    (plugins, rest): (Option<split::Lay>, Vec<String>),
    whole: Option<split::Lay>,
    tag: Option<Tag>,
) -> Result<String, String> {
    let lay = plugins.or(whole).ok_or_else(|| usage(name))?;
    let (branch, message) = match ask(&rest, name)? {
        Ask::Lay(dir) => return lay(root, &dir).map(|copy| copy.display().to_string()),
        Ask::Commit { branch, message } => (branch, message),
    };
    publishable(root, plugins.is_some())?;
    let tag = tag.map(|of| of(root, plugins.is_some())).transpose()?;
    // The tag is checked before the branch moves, so a tag that cannot be set leaves both refs where they were.
    let made = commit::commit_branch(root, &branch, &message, &lay, &|made| match &tag {
        Some(tag) => commit::tag_settable(root, tag, made).map(|_| ()),
        None => Ok(()),
    })?;
    let at = if made.changed { "at" } else { "unchanged at" };
    let line = format!("{name}: {branch} {at} {}", made.commit);
    let Some(tag) = tag else { return Ok(line) };
    commit::tag_at(root, &tag, &made.commit)?;
    Ok(format!("{line}, tagged {tag}"))
}

/// Refused unless the name the checkout's Claude Code manifest gives the plugin is the one the commit is for: the two
/// `plugins`' texts name plugins that are not there before the rename, and after it the branch of the whole delivery
/// stays as it is for those who installed it (realm @nick/craft, node #1112).
fn publishable(root: &Path, plugins: bool) -> Result<(), String> {
    let name = inventory::plugin_name(root);
    let why = match (name.as_str(), plugins) {
        (WHOLE, false) | (REVIEW, true) => return Ok(()),
        (WHOLE, true) => {
            format!("the two plugins' trees are committed only once it names `{REVIEW}`")
        }
        (REVIEW, false) => format!("the whole delivery is committed only while it names `{WHOLE}`"),
        _ => format!("nothing is committed unless it names `{WHOLE}` or `{REVIEW}`"),
    };
    Err(format!("{MANIFEST} names the plugin `{name}`: {why}"))
}

/// The line on `out` and 0, or the failure on `err` and 1, as the JavaScript scripts said them.
fn said(
    name: &str,
    done: Result<String, String>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> io::Result<u8> {
    match done {
        Ok(line) => writeln!(out, "{line}").map(|()| 0),
        Err(why) => writeln!(err, "{name}: {why}").map(|()| 1),
    }
}

#[cfg(test)]
mod commit_tests;
#[cfg(test)]
mod line_endings_tests;
#[cfg(test)]
mod output_tests;
#[cfg(test)]
mod publication_tests;
#[cfg(test)]
mod tests;
