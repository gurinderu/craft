use std::path::{Component, Path, PathBuf};

/// Resolve the identity shared by execution snapshots and filed records before publication.
/// Missing children retain the canonical name of their existing parent.
#[must_use]
pub fn path_name(path: &Path) -> String {
    let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
    resolved(&absolute).display().to_string()
}

/// `path` as the system reaches it, canonical where it exists.
///
/// Else its deepest existing ancestor canonical and the rest as written, `.` components and
/// trailing slashes dropped and `..` kept. No `..` is folded lexically: after a symbolic link it
/// leaves the link's target, not the link, and after a missing directory the system cannot apply
/// it either (realm @nick/craft, node #984). A loop, not a recursion: a name read from a stored
/// record may hold any number of components.
#[must_use]
pub fn resolved(path: &Path) -> PathBuf {
    let mut rest: Vec<Component<'_>> = Vec::new();
    let mut head = path.components();
    loop {
        if let Ok(canonical) = head.as_path().canonicalize() {
            return rest.iter().rev().fold(canonical, |p, c| p.join(c));
        }
        match head.clone().next_back() {
            Some(last @ (Component::Normal(_) | Component::ParentDir)) => {
                head.next_back();
                rest.push(last);
            }
            _ => {
                let at = head.as_path().to_path_buf();
                return rest.iter().rev().fold(at, |p, c| p.join(c));
            }
        }
    }
}
