//! The Claude Code delivery without symlinks. integrations/claude-code reaches the shared skills/, integrations/shared/,
//! content/, integrations/claude-code/src/ and README.md through git symlinks; a clone made with core.symlinks=false
//! (the Windows default) holds one-line text files in their place, and the harness copies those into its plugin cache
//! as they are. So each release commits the delivery, every link dereferenced into real files, as the whole tree of
//! one commit on a branch of its own (`claude-code-plugin`), which the marketplace entry's `url` source names.
//!
//! `--lay <dir> --plugin review|developer` lays one of the two plugins the delivery splits into, by the marks of
//! `skills/deliveries.json` (realm @nick/craft, node #924); `--branch <name> --message <text>` in place of `--lay`
//! commits it, each plugin on a branch of its own. No release commits these trees yet.

use std::fs;
use std::path::{Path, PathBuf};

use super::inputs::{checkout_of, copy_dereferenced, names};
use super::split::{self, Lay, Manifest, carried};
use crate::plugins::{DEVELOPER, REVIEW};
use crate::skills::{MANIFEST, SKILLS};

pub const DELIVERY: &str = "integrations/claude-code";
/// Claude Code's body of the entry skill, the one the delivery carries (realm @nick/craft, node #854).
pub const ENTRY_BODY: &str = "skills/craft/claude-code.md";
const PLUGIN: Manifest = Manifest {
    source: MANIFEST,
    at: ".claude-plugin/plugin.json",
    shared: &["$schema", "version", "author", "license"],
    names_skills: false,
};

/// The plugin's layout `argv`'s `--plugin` names, if any, and `argv` without that option.
pub fn asked(argv: &[String]) -> Result<(Option<Lay>, Vec<String>), String> {
    let plugins: [(&str, Lay); 2] = [("review", lay_review), ("developer", lay_developer)];
    split::asked(argv, &plugins, &plugins)
}

/// A copy of `root`'s Claude Code delivery under `into` with every symlink dereferenced, as an install from a clone
/// with symlinks lays it out: everything but the authored engines (`src/`, which ship built in `workflows/`), and the
/// entry skill holding Claude Code's body alone.
pub fn lay(root: &Path, into: &Path) -> Result<PathBuf, String> {
    super::output::lay(root, into, "claude-code", |copy| write_whole(root, copy))
}

/// The review plugin's tree: the whole delivery, its manifest included, less the skills only the developer plugin
/// carries, and the license, which the whole delivery lacks.
pub fn lay_review(root: &Path, into: &Path) -> Result<PathBuf, String> {
    let (review, developer) = (carried(root, REVIEW)?, carried(root, DEVELOPER)?);
    super::output::lay(root, into, REVIEW, |copy| {
        write_whole(root, copy)?;
        for skill in developer.iter().filter(|s| !review.contains(s)) {
            let dir = copy.join(SKILLS).join(skill);
            fs::remove_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        split::carry(root, copy, "LICENSE")
    })
}

/// The developer plugin's tree ([`split::lay_developer`]).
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
