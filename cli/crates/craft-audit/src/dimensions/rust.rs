//! What the binary reads of a Rust track for its dimensions, before any agent: the audited `.rs`
//! files that hold `unsafe` — Miri runs only over a workspace that has some —, and the audited
//! manifests of library crates meant for publishing — semver is checked only for those, as
//! `rust-audit`'s prompts select them.

use std::path::Path;

use crate::batch::Batch;
use crate::scout::Scouted;

use super::facts::listed;
use super::{RUST, Unneeded};

mod comments;

/// How many files and crates a fact names.
const NAMED: usize = 20;

/// What a Rust track holds for its dimensions.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Survey {
    /// The audited `.rs` files with `unsafe` outside a line comment, and those that did not read,
    /// which may hold it.
    pub unsafe_files: Vec<String>,
    /// The library crates meant for publishing: `name (manifest)`.
    pub published: Vec<String>,
}

/// Whether `text` holds the word `unsafe` outside a line comment. A `//` inside a string, raw
/// string or char literal starts no comment; a literal's own text is searched too, erring toward
/// `unsafe`.
#[must_use]
pub fn holds_unsafe(text: &str) -> bool {
    comments::without_line_comments(text)
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .any(|w| w == "unsafe")
}

/// The library crate the manifest `text` at `path` (under `root`) declares for publishing, as
/// `name (path)`: a `[package]` that publishes and has a `[lib]` or a `src/lib.rs` beside it.
#[must_use]
pub fn published_lib(root: &Path, path: &str, text: &str) -> Option<String> {
    let doc: toml::Table = text.parse().ok()?;
    let package = doc.get("package")?.as_table()?;
    let dir = path.strip_suffix("Cargo.toml")?;
    let roots = workspace_roots(root, dir);
    if !craft_review::project::properties::propose::package_publishes(package, &roots, dir) {
        return None;
    }
    if !doc.contains_key("lib") && !root.join(dir).join("src/lib.rs").is_file() {
        return None;
    }
    let name = package.get("name").and_then(toml::Value::as_str)?;
    Some(format!("{name} ({path})"))
}

/// Ancestor workspaces are inputs even when an audit selects only a member's path.
fn workspace_roots(root: &Path, dir: &str) -> Vec<(String, toml::Table)> {
    Path::new(dir)
        .ancestors()
        .filter_map(|at| {
            let text = std::fs::read_to_string(root.join(at).join("Cargo.toml")).ok()?;
            let doc: toml::Table = text.parse().ok()?;
            if !doc.contains_key("workspace") {
                return None;
            }
            let name = at.to_str()?.replace('\\', "/");
            let name = if name.is_empty() {
                name
            } else {
                format!("{name}/")
            };
            Some((name, doc))
        })
        .collect()
}

/// The Rust track's files, read from the working tree at `root`.
#[must_use]
pub fn survey(root: &Path, scout: &Scouted) -> Survey {
    let files: Vec<String> = scout
        .parts
        .iter()
        .filter(|p| p.profile == "rust")
        .flat_map(|p| &p.batches)
        .flat_map(Batch::paths)
        .collect();
    let read = |p: &str| std::fs::read_to_string(root.join(p)).ok();
    let mut out = Survey::default();
    for f in &files {
        let Some(text) = read(f) else {
            if f.ends_with(".rs") {
                out.unsafe_files
                    .push(format!("{f} (did not read as text: may hold `unsafe`)"));
            }
            continue;
        };
        if f.ends_with(".rs") && holds_unsafe(&text) {
            out.unsafe_files.push(f.clone());
        }
        if Path::new(f).file_name().is_some_and(|n| n == "Cargo.toml")
            && let Some(lib) = published_lib(root, f, &text)
        {
            out.published.push(lib);
        }
    }
    out
}

impl Survey {
    /// Why the project does not need `name`; `None` when it does.
    #[must_use]
    pub fn unneeded(&self, name: &str) -> Option<&'static str> {
        match name {
            "rust-miri" if self.unsafe_files.is_empty() => {
                Some("not needed: no audited Rust file holds `unsafe`")
            }
            "rust-semver" if self.published.is_empty() => Some(
                "not needed: no audited manifest declares a library crate meant for publishing",
            ),
            _ => None,
        }
    }

    /// The Rust dimensions selected, and those not needed with why.
    #[must_use]
    pub fn select(&self) -> (Vec<String>, Vec<Unneeded>) {
        let (mut on, mut off) = (Vec::new(), Vec::new());
        for n in RUST {
            match self.unneeded(n) {
                Some(why) => off.push(Unneeded {
                    name: n.to_owned(),
                    why: why.to_owned(),
                }),
                None => on.push(n.to_owned()),
            }
        }
        (on, off)
    }

    /// What each selected Rust dimension is told of the track, by name.
    #[must_use]
    pub fn facts(&self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        if !self.unsafe_files.is_empty() {
            out.push((
                "rust-miri".to_owned(),
                format!(
                    "The audited Rust files that hold `unsafe` ({}):\n{}",
                    self.unsafe_files.len(),
                    listed(&self.unsafe_files, NAMED)
                ),
            ));
        }
        if !self.published.is_empty() {
            out.push((
                "rust-semver".to_owned(),
                format!(
                    "The library crates meant for publishing ({}), by manifest:\n{}",
                    self.published.len(),
                    listed(&self.published, NAMED)
                ),
            ));
        }
        out
    }
}

#[cfg(test)]
mod tests;
