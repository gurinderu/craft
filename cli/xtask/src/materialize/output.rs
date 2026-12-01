//! Build each host's package in a private stage beside its destination, then put it in the destination's place:
//! nothing that already exists is ever written through, only an empty directory or an earlier layout of the same host
//! is replaced, and a failed layout leaves the previous package as it was.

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

/// What marks a directory as this host's earlier layout: the manifest the layout writes at `file`, a plain file whose
/// `name` is `name`.
pub(super) struct Mark<'a> {
    pub file: &'a str,
    pub name: &'a str,
}

/// The `name` of the JSON manifest at `file`, when it is a plain file (not a link) that names one.
pub(super) fn manifest_name(file: &Path) -> Option<String> {
    if !fs::symlink_metadata(file).ok()?.is_file() {
        return None;
    }
    let json: serde_json::Value = serde_json::from_str(&fs::read_to_string(file).ok()?).ok()?;
    Some(json.get("name")?.as_str()?.to_owned())
}

/// A directory this tool may replace: empty, or an earlier layout of the same host; anything else is someone's.
fn replaceable(package: &Path, mark: &Mark<'_>) -> Result<(), String> {
    let mut entries = fs::read_dir(package).map_err(|e| format!("{}: {e}", package.display()))?;
    // A layout never writes .git: one there, a directory or a worktree's file, is a checkout with work of its own.
    let git = package.join(".git");
    match fs::symlink_metadata(&git) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("{}: {e}", git.display())),
        Ok(_) => {
            return Err(format!(
                "{}: holds a git checkout (.git), refusing to replace it",
                package.display()
            ));
        }
    }
    if entries.next().is_none()
        || manifest_name(&package.join(mark.file)).is_some_and(|name| name == mark.name)
    {
        return Ok(());
    }
    Err(format!(
        "{}: not empty and not a layout this tool laid (no {} naming {}), refusing to replace it",
        package.display(),
        mark.file,
        mark.name
    ))
}

/// Whether `package` holds an earlier layout to replace: absent, or a directory `replaceable` takes; anything else is
/// refused.
fn previous(package: &Path, mark: &Mark<'_>) -> Result<bool, String> {
    match fs::symlink_metadata(package) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(format!("{}: {e}", package.display())),
        Ok(meta) if meta.is_dir() => replaceable(package, mark).map(|()| true),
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
    mark: &Mark<'_>,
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
    let replace = previous(&package, mark)?;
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
    // Reserved first, so even an empty directory that appeared meanwhile is not replaced; rename then replaces only the
    // empty reservation. Unlike a no-replace rename, this needs nothing the filesystem may lack (NFS, FUSE, 9p).
    let laid = fs::create_dir(package).and_then(|()| {
        // A reservation someone filled meanwhile is not empty, so it stays theirs.
        fs::rename(staged, package).inspect_err(|_| {
            drop(fs::remove_dir(package));
        })
    });
    let Err(e) = laid else {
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
