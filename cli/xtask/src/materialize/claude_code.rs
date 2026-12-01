//! The Claude Code delivery without symlinks. integrations/claude-code reaches the shared skills/, integrations/shared/,
//! content/, integrations/claude-code/src/ and README.md through git symlinks; a clone made with core.symlinks=false
//! (the Windows default) holds one-line text files in their place, and the harness copies those into its plugin cache
//! as they are. So each release commits the delivery, every link dereferenced into real files, as the whole tree of
//! one commit on a branch of its own (`claude-code-plugin`), which the marketplace entry's `url` source names.

use std::path::{Path, PathBuf};

use super::inputs::{checkout_of, copy_dereferenced, names};

pub const DELIVERY: &str = "integrations/claude-code";

/// A copy of `root`'s Claude Code delivery under `into` with every symlink dereferenced, as an install from a clone
/// with symlinks lays it out: everything but the authored engines (`src/`, which ship built in `workflows/`).
pub fn lay(root: &Path, into: &Path) -> Result<PathBuf, String> {
    let delivery = root.join(DELIVERY);
    super::output::lay(root, into, "claude-code", |copy| {
        let checkout = checkout_of(root)?;
        for name in names(&delivery)? {
            if name != "src" {
                copy_dereferenced(&checkout, &delivery.join(&name), &copy.join(&name))?;
            }
        }
        Ok(())
    })
}
