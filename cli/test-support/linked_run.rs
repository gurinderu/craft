//! A run directory reached through a symbolic link and `..`: `x/lnk` leads to `real/sub`, so
//! `x/lnk/../1-1` is really `real/1-1` — never the `x/1-1` beside it, which a lexical fold of `..`
//! would name (realm @nick/craft, node #984). One file for the store's, the triage's, the audit's
//! and the binary's tests, each including it by `#[path]`.

use std::path::{Path, PathBuf};

/// Lays `real/sub`, `real/1-1`, `x/1-1`, `x/lnk → real/sub` and `alias → real` under `base`,
/// resolved, and returns `(via, real, beside, alias)`: `x/lnk/../1-1` as a record may spell it,
/// `real/1-1` what it is, `x/1-1` what a lexical fold would name, and the link `alias`.
///
/// # Errors
/// When a directory or a link cannot be made.
pub fn lay(base: &Path) -> std::io::Result<(PathBuf, PathBuf, PathBuf, PathBuf)> {
    std::fs::create_dir_all(base)?;
    let base = base.canonicalize()?;
    for dir in ["real/sub", "real/1-1", "x/1-1"] {
        std::fs::create_dir_all(base.join(dir))?;
    }
    std::os::unix::fs::symlink(base.join("real/sub"), base.join("x/lnk"))?;
    std::os::unix::fs::symlink(base.join("real"), base.join("alias"))?;
    Ok((
        base.join("x/lnk/../1-1"),
        base.join("real/1-1"),
        base.join("x/1-1"),
        base.join("alias"),
    ))
}
