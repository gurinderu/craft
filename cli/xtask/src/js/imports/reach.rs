//! What an import names and the files a set of entries reaches through relative imports, resolved as Node resolves
//! a relative specifier: against the importing file's directory, the path as written, no extension guessed. A
//! type-only import may also name a `.js` module by its declaration file, as TypeScript resolves it.

use std::collections::{BTreeSet, VecDeque};
use std::path::Path;

use super::{Import, imports_of};
use crate::js_boundary::is_script;

/// What an import names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// `node:…`: the runtime has it.
    Builtin,
    /// A bare specifier: an npm package.
    Package,
    /// A file, relative to the walk's root.
    File(String),
}

/// Which imports the walk follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Follow {
    /// Only what is loaded as a value.
    Loads,
    /// What is loaded and what a type checker resolves.
    LoadsAndTypes,
}

/// An import of the visited file with what it names.
pub type Edge = (Import, Target);
/// Whether a path, relative to the walk's root, is a file there.
pub type IsFile<'a> = dyn FnMut(&str) -> Result<bool, String> + 'a;
/// What a walk does with a script and its edges before it goes on; an error stops it.
pub type Visit<'a> = dyn FnMut(&str, &[Edge]) -> Result<(), String> + 'a;

/// Whether Node reads `spec` as a path relative to the importing module.
pub fn is_relative(spec: &str) -> bool {
    spec.starts_with("./") || spec.starts_with("../") || spec == "." || spec == ".."
}

/// `a/b` joined and normalized as `path.posix.normalize(path.posix.join(a, b))`.
pub fn normalize(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|p| *p != "..") => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    if parts.is_empty() {
        ".".to_owned()
    } else {
        parts.join("/")
    }
}

/// What `import` of the file `from` names; `is_file` says whether a path (relative to the root) is a file there.
/// A relative import of nothing there is refused, so a module a caller needs is never silently left out, and so is
/// one that climbs out of the root.
pub fn resolve(from: &str, import: &Import, is_file: &mut IsFile<'_>) -> Result<Target, String> {
    let spec = import.spec.as_str();
    if spec.starts_with("node:") {
        return Ok(Target::Builtin);
    }
    if !is_relative(spec) {
        return Ok(Target::Package);
    }
    let dir = from.rsplit_once('/').map_or(".", |(d, _)| d);
    let rel = normalize(&format!("{dir}/{spec}"));
    if rel == ".." || rel.starts_with("../") {
        return Err(format!(
            "{from} imports {spec}, which resolves outside the checkout"
        ));
    }
    let declaration = rel
        .strip_suffix(".js")
        .filter(|_| !import.value)
        .map(|stem| format!("{stem}.d.ts"));
    for candidate in [Some(rel), declaration].into_iter().flatten() {
        if is_file(&candidate)? {
            return Ok(Target::File(candidate));
        }
    }
    Err(format!(
        "{from} imports {spec}, which is not in the checkout"
    ))
}

/// Every file the `entries` reach through the imports `follow` takes, the entries included, relative to `root`. A
/// script is read and its imports resolved, each handed with its file to `visit` (which may refuse it) before the
/// walk goes on; any other file (Markdown, JSON) is reached and not read.
pub fn reach(
    root: &Path,
    entries: impl IntoIterator<Item = String>,
    follow: Follow,
    is_file: &mut IsFile<'_>,
    visit: &mut Visit<'_>,
) -> Result<BTreeSet<String>, String> {
    let mut queue: VecDeque<String> = entries.into_iter().collect();
    let mut seen: BTreeSet<String> = queue.iter().cloned().collect();
    while let Some(file) = queue.pop_front() {
        if !is_script(&file) {
            continue;
        }
        let text = crate::js::read(&root.join(&file)).map_err(|e| format!("{file}: {e}"))?;
        let mut edges = Vec::new();
        for import in imports_of(&file, &text)? {
            if import.value || follow == Follow::LoadsAndTypes {
                let target = resolve(&file, &import, is_file)?;
                edges.push((import, target));
            }
        }
        visit(&file, &edges)?;
        for (_, target) in edges {
            if let Target::File(next) = target
                && seen.insert(next.clone())
            {
                queue.push_back(next);
            }
        }
    }
    Ok(seen)
}

#[cfg(test)]
mod tests;
