//! The developer plugin Codex's delivery is to split off, `--lay <dir> --plugin developer`, by the marks of
//! `skills/deliveries.json` (realm @nick/craft, node #924). Codex installs the repository root as it stands today, so
//! there is no whole delivery to lay; and it leaves every symlink out of the plugin root it copies, so the tree holds
//! real files only. Nothing publishes it yet: the tool lays it and commits nothing.

use std::path::{Path, PathBuf};

use super::split::{self, Manifest};
use crate::skills::CODEX_MANIFEST;

const PLUGIN: Manifest = Manifest {
    source: CODEX_MANIFEST,
    at: CODEX_MANIFEST,
    shared: &["version", "author", "license", "skills"],
};

/// Where `argv` asks for the tree: `--lay <dir>` and `--plugin developer`, both and nothing else.
pub fn asked(argv: &[String]) -> Result<PathBuf, String> {
    let name = super::CODEX;
    let usage = || {
        format!(
            "usage: {name} --lay <dir> --plugin developer   (nothing is committed: the tree is not published yet)"
        )
    };
    let (mut dir, mut developer) = (None, false);
    for pair in argv.chunks(2) {
        match pair {
            [k, v] if k == "--lay" && !v.is_empty() => dir = Some(PathBuf::from(v)),
            [k, v] if k == "--plugin" && v == "developer" => developer = true,
            _ => return Err(usage()),
        }
    }
    dir.filter(|_| developer).ok_or_else(usage)
}

/// The developer plugin's tree: the skills it carries and a manifest of its own, nothing else.
pub fn lay_developer(root: &Path, into: &Path) -> Result<PathBuf, String> {
    split::lay_developer(root, into, &PLUGIN)
}

#[cfg(test)]
mod tests;
