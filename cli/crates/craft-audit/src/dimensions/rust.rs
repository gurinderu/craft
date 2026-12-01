//! What the binary reads of a Rust track for its dimensions, before any agent: the audited `.rs`
//! files that hold `unsafe` — Miri runs only over a workspace that has some —, and the audited
//! manifests of library crates meant for publishing — semver is checked only for those, as
//! the retired `rust-audit`'s prompts selected them.

use std::path::Path;

use crate::batch::Batch;
use crate::scout::Scouted;

use super::facts::listed;
use super::{RUST, Unneeded};

mod comments;
mod read;

/// How many files and crates a fact names.
const NAMED: usize = 20;

/// What a Rust track holds for its dimensions.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Survey {
    /// The audited `.rs` files with `unsafe` outside a line comment, and those that did not read,
    /// which may hold it.
    pub unsafe_files: Vec<String>,
    /// The library crates meant for publishing: `name (manifest)`, and the manifests that did not
    /// read, or whose workspace manifest did not, which may declare one.
    pub published: Vec<String>,
}

/// Whether `text` holds the word `unsafe` outside a comment. A `//` or `/*` inside a string, raw
/// string or char literal starts no comment, nor does a quote inside a comment start a literal; a
/// literal's own text is searched too, erring toward `unsafe`.
#[must_use]
pub fn holds_unsafe(text: &str) -> bool {
    comments::without_comments(text)
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .any(|w| w == "unsafe")
}

/// The library crate the manifest `text` at `path` (under `root`) declares for publishing, as
/// `name (path)`: a `[package]` that publishes and has a `[lib]` or a `src/lib.rs` beside it. One
/// that inherits `publish` from a workspace manifest that did not read may publish, and says so.
#[must_use]
pub fn published_lib(root: &Path, path: &str, text: &str) -> Option<String> {
    let doc: toml::Table = text.parse().ok()?;
    let package = doc.get("package")?.as_table()?;
    let dir = path.strip_suffix("Cargo.toml")?;
    let inherits = package
        .get("publish")
        .is_some_and(|v| v.get("workspace").is_some());
    let (roots, unread) = match workspace_roots(root, dir) {
        Ok(roots) => (roots, None),
        Err(why) => (Vec::new(), inherits.then_some(why)),
    };
    if unread.is_none()
        && !craft_review::project::properties::propose::package_publishes(package, &roots, dir)
    {
        return None;
    }
    if !doc.contains_key("lib") && !root.join(dir).join("src/lib.rs").is_file() {
        return None;
    }
    let name = package.get("name").and_then(toml::Value::as_str)?;
    Some(match unread {
        Some(why) => format!("{name} ({path}; its workspace manifest {why}: may publish)"),
        None => format!("{name} ({path})"),
    })
}

/// Ancestor workspaces are inputs even when an audit selects only a member's path; one that did
/// not read is why they are unknown.
fn workspace_roots(root: &Path, dir: &str) -> Result<Vec<(String, toml::Table)>, String> {
    let mut out = Vec::new();
    for at in Path::new(dir).ancestors() {
        let Some(name) = at.to_str().map(|n| n.replace('\\', "/")) else {
            continue;
        };
        let manifest = at.join("Cargo.toml");
        let text = read::bounded(&root.join(&manifest), read::MANIFEST_MAX)
            .map_err(|why| format!("{} not read — {why}", manifest.display()))?;
        let Some(doc) = text.and_then(|t| t.parse::<toml::Table>().ok()) else {
            continue;
        };
        if doc.contains_key("workspace") {
            let name = if name.is_empty() {
                name
            } else {
                format!("{name}/")
            };
            out.push((name, doc));
        }
    }
    Ok(out)
}

/// What an audited `.rs` file or manifest at `f` adds to the survey.
fn surveyed(root: &Path, f: &str, out: &mut Survey) {
    let source = f.ends_with(".rs");
    let manifest = Path::new(f).file_name().is_some_and(|n| n == "Cargo.toml");
    if !source && !manifest {
        return;
    }
    let max = if source {
        read::SOURCE_MAX
    } else {
        read::MANIFEST_MAX
    };
    let text = match read::bounded(&root.join(f), max) {
        Ok(Some(text)) => text,
        Ok(None) => return,
        Err(why) if source => {
            out.unsafe_files
                .push(format!("{f} (not read — {why}: may hold `unsafe`)"));
            return;
        }
        Err(why) => {
            out.published.push(format!(
                "{f} (not read — {why}: may declare a library meant for publishing)"
            ));
            return;
        }
    };
    if source && holds_unsafe(&text) {
        out.unsafe_files.push(f.to_owned());
    }
    if manifest && let Some(lib) = published_lib(root, f, &text) {
        out.published.push(lib);
    }
}

/// The Rust track's files, read from the working tree at `root`.
#[must_use]
pub fn survey(root: &Path, scout: &Scouted) -> Survey {
    let mut out = Survey::default();
    let files = scout
        .parts
        .iter()
        .filter(|p| p.profile == "rust")
        .flat_map(|p| &p.batches)
        .flat_map(Batch::paths);
    for f in files {
        surveyed(root, &f, &mut out);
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
