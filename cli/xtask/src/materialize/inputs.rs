//! What a package is laid out of: only what the checkout holds. A clean `git status` says nothing of where a tracked
//! symlink leads, so every input is resolved, links followed, and refused when it lands outside the canonical
//! checkout or inside its git directory; the in-repository links the deliveries project keep working.

use std::fs;
use std::path::{Path, PathBuf};

/// `root` resolved: what every package input must resolve inside.
pub fn checkout_of(root: &Path) -> Result<PathBuf, String> {
    root.canonicalize()
        .map_err(|e| format!("{}: {e}", root.display()))
}

/// `src` resolved, links followed, when it stays inside `checkout` (canonical) and out of its git directory.
pub fn contained(checkout: &Path, src: &Path) -> Result<PathBuf, String> {
    let real = src
        .canonicalize()
        .map_err(|e| format!("{}: {e}", src.display()))?;
    if !real.starts_with(checkout) || real.starts_with(checkout.join(".git")) {
        return Err(format!(
            "{}: resolves to {}, outside the checkout {}; refusing to package it",
            src.display(),
            real.display(),
            checkout.display()
        ));
    }
    Ok(real)
}

/// `src` copied to `dst` through every symlink that stays in `checkout` (canonical); a file keeps its mode, so an
/// executable stays one in the commit.
pub fn copy_dereferenced(checkout: &Path, src: &Path, dst: &Path) -> Result<(), String> {
    let real = contained(checkout, src)?;
    let meta = fs::metadata(&real).map_err(|e| format!("{}: {e}", src.display()))?;
    if !meta.is_dir() {
        return fs::copy(&real, dst)
            .map(|_| ())
            .map_err(|e| format!("copying {} to {}: {e}", src.display(), dst.display()));
    }
    fs::create_dir_all(dst).map_err(|e| format!("{}: {e}", dst.display()))?;
    for name in names(&real)? {
        copy_dereferenced(checkout, &src.join(&name), &dst.join(&name))?;
    }
    Ok(())
}

/// The entries of the directory `dir`, by name.
pub fn names(dir: &Path) -> Result<Vec<String>, String> {
    let entries = fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut out = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| format!("{}: {e}", dir.display()))?;
        let name = entry.file_name().into_string();
        out.push(name.map_err(|n| {
            format!(
                "{}: a name that is not UTF-8: {}",
                dir.display(),
                n.display()
            )
        })?);
    }
    out.sort();
    Ok(out)
}
