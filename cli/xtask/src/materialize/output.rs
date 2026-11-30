//! Build each host's package in a private stage beside its destination, then put it in the destination's place:
//! nothing that already exists is ever written through, and a failed layout leaves the previous package as it was.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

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

/// Whether `package` holds an earlier layout to replace: absent, or a real directory; anything else is refused.
fn previous(package: &Path) -> Result<bool, String> {
    match fs::symlink_metadata(package) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(format!("{}: {e}", package.display())),
        Ok(meta) if meta.is_dir() => Ok(true),
        Ok(meta) if meta.file_type().is_symlink() => Err(format!(
            "{}: a symlink, refusing to lay a package through it",
            package.display()
        )),
        Ok(_) => Err(format!(
            "{}: not a directory, refusing to replace it",
            package.display()
        )),
    }
}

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
    let replace = previous(&package)?;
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
    publish(stage, &staged, &package, replace)?;
    Ok(into.join(host))
}

/// `staged` put at `package`; a previous package is moved into `stage` first and goes with it, its links unfollowed.
fn publish(
    stage: tempfile::TempDir,
    staged: &Path,
    package: &Path,
    replace: bool,
) -> Result<(), String> {
    let old = stage.path().join(".previous");
    if replace {
        fs::rename(package, &old)
            .map_err(|e| format!("moving the previous {} aside: {e}", package.display()))?;
    }
    // Without replacing even an empty directory that appeared meanwhile.
    let Err(e) = tempfile::TempPath::try_from_path(staged)
        .map_err(|e| e.to_string())?
        .persist_noclobber(package)
    else {
        return Ok(());
    };
    let mut why = format!("laying the package at {}: {e}", package.display());
    if replace && let Err(back) = fs::rename(&old, package) {
        let kept = stage.keep().join(".previous");
        why = format!(
            "{why}; the previous package is kept at {}: {back}",
            kept.display()
        );
    }
    Err(why)
}

#[cfg(test)]
mod tests;
