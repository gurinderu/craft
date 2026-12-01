use std::path::{Path, PathBuf};

/// Resolve the identity shared by execution snapshots and filed records before publication.
/// Missing children retain the canonical name of their existing parent.
#[must_use]
pub fn path_name(path: &Path) -> String {
    let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
    resolve(&crate::git::lexical(&absolute))
        .display()
        .to_string()
}

fn resolve(path: &Path) -> PathBuf {
    if let Ok(canonical) = path.canonicalize() {
        return canonical;
    }
    match (path.parent(), path.file_name()) {
        (Some(parent), Some(name)) => resolve(parent).join(name),
        _ => path.to_owned(),
    }
}
