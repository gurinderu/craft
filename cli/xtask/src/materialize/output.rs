//! Reserve a new package directory before either host starts copying into it.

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

pub(super) fn create(root: &Path, into: &Path, host: &str) -> Result<PathBuf, String> {
    let checkout = root
        .canonicalize()
        .map_err(|e| format!("{}: {e}", root.display()))?;
    let parent = prospective_dir(into).map_err(|e| format!("{}: {e}", into.display()))?;
    let package = parent.join(host);
    if package.starts_with(checkout) {
        return Err(format!(
            "{}: choose a layout directory outside the checkout",
            package.display()
        ));
    }
    fs::create_dir_all(&parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    // Unlike create_dir_all, mkdir refuses every occupied child, even an empty directory or a dangling link.
    fs::create_dir(&package)
        .map_err(|e| format!("creating a fresh package at {}: {e}", package.display()))?;
    Ok(into.join(host))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_file_cannot_be_a_prospective_parent() {
        let scratch = tempfile::tempdir().unwrap();
        let file = scratch.path().join("file");
        fs::write(&file, "keep").unwrap();
        assert_eq!(
            prospective_dir(&file.join("child")).unwrap_err().kind(),
            io::ErrorKind::NotADirectory
        );
    }
}
