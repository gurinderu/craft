use std::path::{Component, Path, PathBuf};

/// Resolve the identity shared by execution snapshots and filed records before publication.
/// Missing children retain the canonical name of their existing parent.
#[must_use]
pub fn path_name(path: &Path) -> String {
    let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
    resolved(&absolute).display().to_string()
}

/// `path` as the system reaches it: canonical where it exists; else its deepest existing ancestor
/// canonical and the rest as written, `.` components and trailing slashes dropped and `..` kept.
/// No `..` is folded lexically: after a symbolic link it leaves the link's target, not the link,
/// and after a missing directory the system cannot apply it either (realm @nick/craft, node #984).
#[must_use]
pub fn resolved(path: &Path) -> PathBuf {
    if let Ok(canonical) = path.canonicalize() {
        return canonical;
    }
    let mut parts = path.components();
    match parts.next_back() {
        Some(last @ (Component::Normal(_) | Component::ParentDir)) => {
            resolved(parts.as_path()).join(last)
        }
        _ => path.to_owned(),
    }
}
