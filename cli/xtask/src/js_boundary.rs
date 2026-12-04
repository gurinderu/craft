//! `cargo xtask check-js-boundary`: a tracked JavaScript or TypeScript file has exactly one home, integrations/
//! (realm @nick/craft, node #562). Tracked is what git's index holds: a file deleted from the working tree but not
//! from the index still counts, an untracked one does not.

use std::io::{self, Write};
use std::path::Path;
use std::process::Command;

use crate::checks::no_arguments;
use crate::cli::{FAILED, PASSED};

pub const NAME: &str = "check-js-boundary";

/// The tracked paths, among `tracked`, that are JavaScript or TypeScript outside integrations/.
pub fn outside<'a>(tracked: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
    tracked
        .filter(|f| is_script(f) && !f.starts_with("integrations/"))
        .collect()
}

/// Whether `path` ends in `.js`, `.mjs`, `.cjs`, `.ts`, `.mts` or `.cts`, each also with an `x` after it.
pub fn is_script(path: &str) -> bool {
    let Some((_, ext)) = path.rsplit_once('.') else {
        return false;
    };
    let ext = ext.strip_prefix(['c', 'm']).unwrap_or(ext);
    let ext = ext.strip_suffix('x').unwrap_or(ext);
    ext == "js" || ext == "ts"
}

/// Every path git tracks in `root`, or `None` when git cannot list them.
pub fn tracked(root: &Path) -> Option<String> {
    let listed = Command::new("git")
        .args(["ls-files", "-z"])
        .current_dir(root)
        .output()
        .ok()
        .filter(|o| o.status.success())?;
    Some(String::from_utf8_lossy(&listed.stdout).into_owned())
}

pub fn run(
    root: &Path,
    args: &[String],
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> io::Result<u8> {
    if let Some(code) = no_arguments(NAME, args, err)? {
        return Ok(code);
    }
    let Some(listed) = tracked(root) else {
        writeln!(err, "cannot enumerate tracked files")?;
        return Ok(FAILED);
    };
    let outside = outside(listed.split('\0'));
    writeln!(out, "checked tracked JavaScript/TypeScript boundary")?;
    for f in &outside {
        writeln!(err, "outside integrations: {f}")?;
    }
    Ok(if outside.is_empty() { PASSED } else { FAILED })
}

#[cfg(test)]
mod tests;
