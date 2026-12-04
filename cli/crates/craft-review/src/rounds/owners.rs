//! Whose a finding of one check over several profiles' parts is (realm @nick/craft, node #845): the
//! profile whose part holds its file, the file read as the path from the repository's top its track
//! names, however the agent spelled it — `./x`, an absolute path inside the repository, `a/../x`.
//!
//! A file in no member's part — outside every part, in another profile's part, or a path that leaves
//! the repository — is the check's first member's. The pool holds a finding once, under one profile;
//! a path that names no member's part gives no ground to prefer another member, and the first is
//! the check's own profile (its task id), whose finding it would be had no other profile planned the
//! lens. The other members are judged, dry or not, by what their own files held.

use std::collections::BTreeMap;

/// Each path the run's tracks read, by the profile of its track, and the repository's top the
/// paths are read from.
#[derive(Debug, Clone, Default)]
pub struct Owners {
    root: String,
    by_path: BTreeMap<String, String>,
}

impl Owners {
    /// The owners of `by_path`'s paths, read from the repository's top `root`.
    #[must_use]
    pub fn new(root: impl Into<String>, by_path: BTreeMap<String, String>) -> Self {
        Self {
            root: root.into(),
            by_path,
        }
    }

    /// The place in `members` of the one whose part holds `file`, else the first's; `None` when
    /// there is no member.
    #[must_use]
    pub fn of(&self, file: &str, members: &[&str]) -> Option<usize> {
        let owner = path(file, &self.root).and_then(|p| self.by_path.get(&p));
        owner
            .and_then(|o| members.iter().position(|m| m == o))
            .or_else(|| (!members.is_empty()).then_some(0))
    }
}

/// `file` as the path from the repository's top `root` a track names: a leading `./` and an
/// absolute `root` read away ([`crate::anchor::from_top`]), then each `.` and empty component
/// dropped and each `..` taking back the one before it; `None` for a path that leaves the
/// repository.
fn path(file: &str, root: &str) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    for c in crate::anchor::from_top(file, root)?.split('/') {
        match c {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            c => parts.push(c),
        }
    }
    Some(parts.join("/"))
}

#[cfg(test)]
mod tests;
