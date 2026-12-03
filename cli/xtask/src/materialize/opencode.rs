//! The OpenCode 2.x package: what `opencode plugin add git+https://github.com/gurinderu/craft#opencode-v<X.Y.Z>`
//! installs (realm @nick/craft, node #515; the install surface observed on 2.2.7, #514). 2.x installs a git package
//! with npm's Arborist and scripts off, and refuses one whose package.json has a `prepare` script — the repository
//! root has one — so each release lays out a tree of its own with a package.json and no scripts. The tree keeps the
//! checkout's relative layout (integrations/opencode/plugin/…, integrations/shared/…, skills/…), so the plugin's
//! `../../shared/` imports and the craft binary's `plugin_path` lookups resolve in it as they do in a checkout; only
//! OpenCode's own skills (`files::OWN_SKILLS`) are laid at `skills/<name>/` in place of the checkout's of that name
//! (#854). 1.x keeps install.sh (#497, #498).

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use regex::Regex;
use serde::Serialize;

use super::inputs::{checkout_of, contained, copy_dereferenced};

mod files;

pub use files::{SKIPPED_SKILLS, host_markdown, own_skills, package_files, source_of};

pub const TAG_PREFIX: &str = "opencode-v";
/// The plugin reads this name in the package root to know it runs from the package (plugin/package-content.ts).
pub const PACKAGE_NAME: &str = "craft-opencode";
const PLUGIN: &str = "integrations/opencode/plugin";
const SERVER: &str = "./integrations/opencode/plugin/index.ts";
const TUI: &str = "./integrations/opencode/plugin/tui/tui.mjs";
/// The entry older skills ran with node, kept in the package for one release though no Markdown names it any more.
const KEPT_STUB: &str = "integrations/shared/engine-source-map.mjs";

/// What the package loads without an import, relative to the checkout: its two exports and the stub it keeps.
pub fn entries() -> [&'static str; 3] {
    [
        SERVER.trim_start_matches("./"),
        TUI.trim_start_matches("./"),
        KEPT_STUB,
    ]
}

#[derive(Serialize)]
struct Exports {
    #[serde(rename = "./server")]
    server: &'static str,
    #[serde(rename = "./tui")]
    tui: &'static str,
}

/// The package's own package.json, its keys in this order.
#[derive(Serialize)]
struct PackageJson<'a> {
    name: &'static str,
    version: &'a str,
    description: &'static str,
    license: &'static str,
    #[serde(rename = "type")]
    kind: &'static str,
    exports: Exports,
    files: Vec<String>,
}

/// The package.json text: its two entries, no dependencies and no scripts — 2.x refuses a git package that has a
/// `prepare`, and installs with scripts off anyway. `files` are the top-level names of what the package carries.
pub fn package_json(files: &[String], version: &str) -> Result<String, String> {
    let top: BTreeSet<String> = files
        .iter()
        .map(|f| f.split('/').next().unwrap_or(f).to_owned())
        .collect();
    let json = PackageJson {
        name: PACKAGE_NAME,
        version,
        description: "craft: AI code review and code-quality skills for OpenCode 2.x.",
        license: "MIT",
        kind: "module",
        exports: Exports {
            server: SERVER,
            tui: TUI,
        },
        files: top.into_iter().collect(),
    };
    serde_json::to_string_pretty(&json)
        .map(|text| format!("{text}\n"))
        .map_err(|e| format!("package.json: {e}"))
}

/// The release version, release-please's manifest's.
pub fn release_version(root: &Path) -> Result<String, String> {
    let file = ".release-please-manifest.json";
    let at = contained(&checkout_of(root)?, &root.join(file))?;
    let text = fs::read_to_string(at).map_err(|e| format!("{file}: {e}"))?;
    let manifest: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("{file}: {e}"))?;
    if !manifest.is_object() {
        return Err(format!("{file}: not a JSON object"));
    }
    match manifest.get(".").and_then(serde_json::Value::as_str) {
        Some(v) if !v.is_empty() => Ok(v.to_owned()),
        _ => Err(format!("{file} names no version for \".\"")),
    }
}

/// The package laid out under `into`; its root.
pub fn lay(root: &Path, into: &Path) -> Result<PathBuf, String> {
    let files = package_files(root)?;
    super::output::lay(root, into, "opencode", |out| {
        write_package(root, out, &files)
    })
}

fn write_package(root: &Path, out: &Path, files: &[String]) -> Result<(), String> {
    let checkout = checkout_of(root)?;
    let own = own_skills(root)?;
    for file in files {
        let to = out.join(file);
        if let Some(dir) = to.parent() {
            fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        copy_dereferenced(&checkout, &root.join(source_of(&own, file)), &to)?;
    }
    let json = package_json(files, &release_version(root)?)?;
    let at = out.join("package.json");
    fs::write(&at, json).map_err(|e| format!("{}: {e}", at.display()))
}

/// The `integrations/shared/*.mjs` scripts the Markdown among `files` (relative to `root`) names, sorted: a shipped
/// skill, agent or command tells the model to run them.
pub fn scripts_named(root: &Path, files: &[String]) -> Result<Vec<String>, String> {
    let script = Regex::new(r"(?-u:\b)integrations/shared/[A-Za-z0-9_.-]+\.mjs(?-u:\b)")
        .map_err(|e| e.to_string())?;
    let mut named = BTreeSet::new();
    for f in files.iter().filter(|f| f.ends_with(".md")) {
        let text = crate::js::read(&root.join(f)).map_err(|e| format!("{f}: {e}"))?;
        named.extend(script.find_iter(&text).map(|m| m.as_str().to_owned()));
    }
    Ok(named.into_iter().collect())
}

#[cfg(test)]
pub(super) mod tests;
