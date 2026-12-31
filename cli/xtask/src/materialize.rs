//! The two symlink-free deliveries a release commits on branches of their own (realm @nick/craft, node #515):
//! - `cargo xtask materialize-claude-code --branch <name> --message <text>` — integrations/claude-code with every
//!   link dereferenced, as the whole tree of the next commit of `<name>` (.github/workflows/claude-code-plugin.yml);
//! - `cargo xtask materialize-opencode --branch <name> --message <text>` — the OpenCode 2.x package, committed the
//!   same way and tagged `opencode-v<version>` (.github/workflows/opencode-plugin.yml).
//!
//! Each runs in a clean checkout of a ref and prints the commit; a tree equal to the branch head's commits nothing.
//! Pushing is the caller's. `--lay <dir>` only lays the tree out under `<dir>` and prints its root: what the plugin
//! validator and the tests that run the packages read; `materialize-claude-code --lay <dir> --plugin review|developer`
//! lays one of the two plugins the delivery splits into, which no release commits yet ([`claude_code`]),
//! `materialize-opencode --lay <dir> --plugin review` the OpenCode package of the review one ([`opencode`]), and
//! `cargo xtask materialize-codex --lay <dir> --plugin review|developer`, which only lays, one of Codex's two
//! ([`codex`]). The package child stays outside the checkout and must be absent or an empty directory: anything else
//! there, a package laid before included, is refused untouched.

use std::io::{self, Write};
use std::path::{Path, PathBuf};

mod claude_code;
mod codex;
mod commit;
mod inputs;
mod opencode;
mod output;
mod split;

pub use opencode::entries as opencode_entries;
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

/// `--branch <name> --message <text>`, both given and not empty, or `--lay <dir>` alone.
fn ask(argv: &[String], name: &str) -> Result<Ask, String> {
    let plugin = if name == CLAUDE_CODE {
        " [--plugin review|developer]"
    } else {
        " [--plugin review]"
    };
    let usage = || {
        format!("usage: {name} --branch <name> --message <text>   (or {name} --lay <dir>{plugin})")
    };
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
    let done = claude_code::asked(argv).and_then(|(lay, rest)| match ask(&rest, CLAUDE_CODE)? {
        Ask::Lay(dir) => lay(root, &dir).map(|copy| copy.display().to_string()),
        Ask::Commit { branch, message } => {
            let made =
                commit::commit_branch(root, &branch, &message, &claude_code::lay, &|_| Ok(()))?;
            let at = if made.changed { "at" } else { "unchanged at" };
            Ok(format!("{CLAUDE_CODE}: {branch} {at} {}", made.commit))
        }
    });
    said(CLAUDE_CODE, done, out, err)
}

/// `cargo xtask materialize-codex`.
pub fn run_codex(
    root: &Path,
    argv: &[String],
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> io::Result<u8> {
    let done = codex::asked(argv)
        .and_then(|(lay, dir)| lay(root, &dir))
        .map(|copy| copy.display().to_string());
    said(CODEX, done, out, err)
}

/// `cargo xtask materialize-opencode`.
pub fn run_opencode(
    root: &Path,
    argv: &[String],
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> io::Result<u8> {
    let done = opencode::asked(argv).and_then(|(lay, rest)| match ask(&rest, OPENCODE)? {
        Ask::Lay(dir) => lay(root, &dir).map(|copy| copy.display().to_string()),
        Ask::Commit { branch, message } => {
            let tag = format!(
                "{}{}",
                opencode::TAG_PREFIX,
                opencode::release_version(root)?
            );
            // The tag is checked before the branch moves, so a tag that cannot be set leaves both refs where they were.
            let made = commit::commit_branch(root, &branch, &message, &opencode::lay, &|made| {
                commit::tag_settable(root, &tag, made).map(|_| ())
            })?;
            commit::tag_at(root, &tag, &made.commit)?;
            let at = if made.changed { "at" } else { "unchanged at" };
            Ok(format!(
                "{OPENCODE}: {branch} {at} {}, tagged {tag}",
                made.commit
            ))
        }
    });
    said(OPENCODE, done, out, err)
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
mod output_tests;
#[cfg(test)]
mod publication_tests;
#[cfg(test)]
mod tests;
