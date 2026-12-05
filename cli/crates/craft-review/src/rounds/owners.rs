//! Whose a finding of one check over several profiles' parts is (realm @nick/craft, node #845): the
//! profile whose part holds its file, the file read as the path from the repository's top its track
//! names, however the agent spelled it — `./x`, an absolute path inside the repository, `a/../x`.
//!
//! An absolute path is read from the repository's top. A relative one is read first from the
//! directory the run started in, which every prompt tells the agents their paths are relative to
//! ([`crate::prompts::work_directive`]), then from the top, as git prints paths whatever directory
//! it runs in — so an agent that followed the prompt and one that copied git's paths both reach the
//! file's owner. The start directory comes first because it is what the agents were told; a run
//! started at the top reads the two alike.
//!
//! A file in no member's part — outside every part, in another profile's part, or a path that leaves
//! the repository — is the check's first member's. The pool holds a finding once, under one profile;
//! a path that names no member's part gives no ground to prefer another member, and the first is
//! the check's own profile (its task id), whose finding it would be had no other profile planned the
//! lens. The other members are judged, dry or not, by what their own files held.

use std::collections::BTreeMap;

/// Each path the run's tracks read, by the profile of its track, with the repository's top the
/// paths are read from and the directory the run started in, as a path from the top.
#[derive(Debug, Clone, Default)]
pub struct Owners {
    top: String,
    start: String,
    by_path: BTreeMap<String, String>,
}

impl Owners {
    /// The owners of `by_path`'s paths, read from the repository's top `top`, of a run started in
    /// the directory `start`; a start outside `top` reads relative paths from the top alone.
    #[must_use]
    pub fn new(top: impl Into<String>, start: &str, by_path: BTreeMap<String, String>) -> Self {
        let top = top.into();
        let start = if start.trim_end_matches('/') == top.trim_end_matches('/') {
            String::new()
        } else {
            crate::anchor::from_top(start, &top)
                .and_then(fold)
                .unwrap_or_default()
        };
        Self {
            top,
            start,
            by_path,
        }
    }

    /// The place in `members` of the one whose part holds `file`, else the first's; `None` when
    /// there is no member.
    #[must_use]
    pub fn of(&self, file: &str, members: &[&str]) -> Option<usize> {
        let owner = self
            .readings(file)
            .into_iter()
            .find_map(|p| self.by_path.get(&p));
        owner
            .and_then(|o| members.iter().position(|m| m == o))
            .or_else(|| (!members.is_empty()).then_some(0))
    }

    /// The paths from the top `file` may name, in the order they are tried: an absolute one read
    /// from the top; a relative one from the start directory, then from the top.
    fn readings(&self, file: &str) -> Vec<String> {
        if file.starts_with('/') {
            return crate::anchor::from_top(file, &self.top)
                .and_then(fold)
                .into_iter()
                .collect();
        }
        let from_start = (!self.start.is_empty()).then(|| format!("{}/{file}", self.start));
        from_start
            .iter()
            .map(String::as_str)
            .chain([file])
            .filter_map(fold)
            .collect()
    }
}

/// `path`, relative, with each `.` and empty component dropped and each `..` taking back the one
/// before it; `None` for a path that climbs above where it starts.
fn fold(path: &str) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    for c in path.split('/') {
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
