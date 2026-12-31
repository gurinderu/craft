//! The Claude Code delivery without symlinks. integrations/claude-code reaches the shared skills/, integrations/shared/,
//! content/, integrations/claude-code/src/ and README.md through git symlinks; a clone made with core.symlinks=false
//! (the Windows default) holds one-line text files in their place, and the harness copies those into its plugin cache
//! as they are. So each release commits the delivery, every link dereferenced into real files, as the whole tree of
//! one commit on a branch of its own (`claude-code-plugin`), which the marketplace entry's `url` source names.
//!
//! `--lay <dir> --plugin review|developer` lays one of the two plugins the delivery splits into, by the marks of
//! `skills/deliveries.json` (realm @nick/craft, node #924). No release commits these trees yet, and `--plugin` with
//! `--branch` is refused.

use std::fs;
use std::path::{Path, PathBuf};

use super::inputs::{checkout_of, copy_dereferenced, names};
use super::split::{self, Manifest, carried};
use crate::plugins::{DEVELOPER, REVIEW};
use crate::skills::{MANIFEST, SKILLS};

pub const DELIVERY: &str = "integrations/claude-code";
/// Claude Code's body of the entry skill, the one the delivery carries (realm @nick/craft, node #854).
pub const ENTRY_BODY: &str = "skills/craft/claude-code.md";
const PLUGIN: Manifest = Manifest {
    source: MANIFEST,
    at: ".claude-plugin/plugin.json",
    shared: &["$schema", "version", "author", "license"],
};

type Lay = fn(&Path, &Path) -> Result<PathBuf, String>;

/// The layout `argv` asks for — the whole delivery, or the plugin `--plugin` names — and `argv` without that option.
pub fn asked(argv: &[String]) -> Result<(Lay, Vec<String>), String> {
    let mut rest = argv.to_vec();
    let Some(at) = argv.iter().step_by(2).position(|k| k == "--plugin") else {
        return Ok((lay, rest));
    };
    let option: Vec<String> = rest.drain(at * 2..argv.len().min(at * 2 + 2)).collect();
    if rest.iter().any(|a| a == "--branch") {
        return Err("--plugin goes with --lay <dir>, not --branch: the two plugins' trees are not published yet".to_owned());
    }
    match option.get(1).map(String::as_str) {
        Some("review") => Ok((lay_review, rest)),
        Some("developer") => Ok((lay_developer, rest)),
        _ => Err("--plugin takes review or developer".to_owned()),
    }
}

/// A copy of `root`'s Claude Code delivery under `into` with every symlink dereferenced, as an install from a clone
/// with symlinks lays it out: everything but the authored engines (`src/`, which ship built in `workflows/`), and the
/// entry skill holding Claude Code's body alone.
pub fn lay(root: &Path, into: &Path) -> Result<PathBuf, String> {
    super::output::lay(root, into, "claude-code", |copy| write_whole(root, copy))
}

/// The review plugin's tree: the whole delivery, its manifest included, less the skills only the developer plugin
/// carries.
pub fn lay_review(root: &Path, into: &Path) -> Result<PathBuf, String> {
    let (review, developer) = (carried(root, REVIEW)?, carried(root, DEVELOPER)?);
    super::output::lay(root, into, REVIEW, |copy| {
        write_whole(root, copy)?;
        for skill in developer.iter().filter(|s| !review.contains(s)) {
            let dir = copy.join(SKILLS).join(skill);
            fs::remove_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        Ok(())
    })
}

/// The developer plugin's tree: the skills it carries and a manifest of its own, nothing else.
pub fn lay_developer(root: &Path, into: &Path) -> Result<PathBuf, String> {
    split::lay_developer(root, into, &PLUGIN)
}

/// The whole delivery written into `copy`.
fn write_whole(root: &Path, copy: &Path) -> Result<(), String> {
    let delivery = root.join(DELIVERY);
    let checkout = checkout_of(root)?;
    for name in names(&delivery)? {
        if name != "src" {
            copy_dereferenced(&checkout, &delivery.join(&name), &copy.join(&name))?;
        }
    }
    split::lay_entry(root, copy, ENTRY_BODY)
}
