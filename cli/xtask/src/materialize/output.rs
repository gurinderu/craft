//! Build each host's package in a private stage beside its destination, then put it in the destination's place: the
//! destination may be absent or an empty directory, anything else is refused untouched, and a failed layout leaves
//! nothing behind. Every tree of every host is laid here, so here each gets the checkout's line-ending rule.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::inputs::copy_dereferenced;

/// The rule that keeps LF in a clone whatever its user's `core.autocrlf` (realm @nick/craft, node #1124). A host clones
/// a tree from a branch or a tag of its own, where the repository's rule does not reach.
const ATTRIBUTES: &str = ".gitattributes";

/// Resolve existing ancestors (including links and `..`) before creating any missing parents.
fn prospective_dir(dir: &Path) -> io::Result<PathBuf> {
    let absolute = std::path::absolute(dir)?;
    let mut at = absolute.as_path();
    let mut missing = Vec::new();
    loop {
        match at.canonicalize() {
            Ok(mut resolved) => {
                resolved.extend(missing.into_iter().rev());
                return Ok(resolved);
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                let (Some(name), Some(parent)) = (at.file_name(), at.parent()) else {
                    return Err(e);
                };
                missing.push(name);
                at = parent;
            }
            Err(e) => return Err(e),
        }
    }
}

/// `package` absent or an empty real directory; anything that holds content, an earlier layout included, is refused.
fn vacant(package: &Path) -> Result<(), String> {
    let refuse = |what: &str| {
        Err(format!(
            "{}: {what}, refusing to lay a package there; remove it or choose another directory",
            package.display()
        ))
    };
    match fs::symlink_metadata(package) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("{}: {e}", package.display())),
        Ok(meta) if meta.file_type().is_symlink() => refuse("a symlink"),
        Ok(meta) if !meta.is_dir() => refuse("not a directory"),
        Ok(_) => {
            let mut entries =
                fs::read_dir(package).map_err(|e| format!("{}: {e}", package.display()))?;
            if entries.next().is_none() {
                Ok(())
            } else {
                refuse("not empty")
            }
        }
    }
}

/// What `write` writes, and the checkout's [`ATTRIBUTES`] at the root of it, laid at `host` under `into`; the tree's root.
pub(super) fn lay(
    root: &Path,
    into: &Path,
    host: &str,
    write: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<PathBuf, String> {
    let checkout = root
        .canonicalize()
        .map_err(|e| format!("{}: {e}", root.display()))?;
    let parent = prospective_dir(into).map_err(|e| format!("{}: {e}", into.display()))?;
    let package = parent.join(host);
    if package.starts_with(&checkout) || checkout.starts_with(&package) {
        return Err(format!(
            "{}: choose a layout directory outside the checkout",
            package.display()
        ));
    }
    vacant(&package)?;
    fs::create_dir_all(&parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    let mut builder = tempfile::Builder::new();
    #[cfg(unix)]
    builder.permissions(std::os::unix::fs::PermissionsExt::from_mode(0o700));
    let stage = builder
        .tempdir_in(&parent)
        .map_err(|e| format!("staging in {}: {e}", parent.display()))?;
    let staged = stage.path().join(host);
    fs::create_dir(&staged).map_err(|e| format!("{}: {e}", staged.display()))?;
    write(&staged)?;
    copy_dereferenced(&checkout, &root.join(ATTRIBUTES), &staged.join(ATTRIBUTES))?;
    publish(&staged, &package)?;
    Ok(into.join(host))
}

/// `staged` put at `package`, reserved first; an empty directory already there is taken in place of a reservation.
fn publish(staged: &Path, package: &Path) -> Result<(), String> {
    let reserved = match fs::create_dir(package) {
        Ok(()) => true,
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => false,
        Err(e) => return Err(format!("reserving {}: {e}", package.display())),
    };
    place(staged, package, reserved)
}

/// On Unix, rename(2) replaces only an empty directory, so whatever filled `package` since it was checked stays as it
/// is; Windows does not guarantee a rename over an existing empty directory. A reservation of ours is released on
/// failure only while still empty: one someone filled meanwhile stays theirs.
fn place(staged: &Path, package: &Path, reserved: bool) -> Result<(), String> {
    fs::rename(staged, package).map_err(|e| {
        if reserved {
            drop(fs::remove_dir(package));
        }
        format!("laying the package at {}: {e}", package.display())
    })
}

#[cfg(test)]
mod tests;
