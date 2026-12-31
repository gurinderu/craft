//! The OpenCode 2.x package: what `opencode plugin add git+https://github.com/gurinderu/craft#opencode-v<X.Y.Z>`
//! installs (realm @nick/craft, node #515; the install surface observed on 2.2.7, #514). 2.x installs a git package
//! with npm's Arborist and scripts off, and refuses one whose package.json has a `prepare` script — the repository
//! root has one — so each release lays out a tree of its own with a package.json and no scripts. The tree keeps the
//! checkout's relative layout (integrations/opencode/plugin/…, integrations/shared/…, skills/…), so the plugin's
//! `../../shared/` imports and the craft binary's `plugin_path` lookups resolve in it as they do in a checkout; only
//! OpenCode's own skills (`files::OWN_SKILLS`) are laid at `skills/<name>/` in place of the checkout's of that name
//! (#854). 1.x keeps install.sh (#497, #498).
//!
//! `--lay <dir> --plugin review|developer` lays one of the two plugins' packages, by the marks of
//! `skills/deliveries.json` (#924). The review's is the same package less the skills marked `developer` alone, plus the
//! root README and license, under the same package name, in the directory of the tag the binary looks for it at
//! (cli/bin/craft/src/run/package.rs). The
//! developer's is its skills, the entry that registers them (integrations/opencode/plugin/developer.ts), a README of
//! its own and the license, under a name of its own, with nothing the binary would know craft's root by. `--branch
//! <name> --message <text> --plugin both` commits the two as one commit under the one tag; no release does yet.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use regex::Regex;
use serde::Serialize;

use super::inputs::{checkout_of, contained, copy_dereferenced};
use super::split::{self, DEVELOPER_DESCRIPTION, Lay, carried, carry};
use crate::plugins::{DEVELOPER, REVIEW};
use crate::skills::SKILLS;

mod files;

pub use files::{
    SKIPPED_SKILLS, files_under, host_markdown, module_closure, own_skills, package_files,
    review_files, source_of,
};

const TAG_PREFIX: &str = "opencode-v";
/// release-please's manifest: the packages' and their tag's version.
const RELEASED: &str = ".release-please-manifest.json";
/// The plugin reads this name in the package root to know it runs from the package (plugin/package-content.ts).
pub const PACKAGE_NAME: &str = "craft-opencode";
const PLUGIN: &str = "integrations/opencode/plugin";
const SERVER: &str = "./integrations/opencode/plugin/index.ts";
const TUI: &str = "./integrations/opencode/plugin/tui/tui.mjs";
/// The developer package's one export.
const DEVELOPER_SERVER: &str = "./integrations/opencode/plugin/developer.ts";

/// What the package loads without an import, relative to the checkout: its two exports.
pub fn entries() -> [&'static str; 2] {
    [
        SERVER.trim_start_matches("./"),
        TUI.trim_start_matches("./"),
    ]
}

/// What a package of either plugin loads without an import, relative to the checkout: the roots `check-js-scope` walks
/// from for OpenCode.
pub fn host_entries() -> [&'static str; 3] {
    let [server, tui] = entries();
    [server, tui, DEVELOPER_SERVER.trim_start_matches("./")]
}

#[derive(Serialize)]
struct Exports {
    #[serde(rename = "./server")]
    server: &'static str,
    #[serde(rename = "./tui", skip_serializing_if = "Option::is_none")]
    tui: Option<&'static str>,
}

/// What a package.json says of the package itself.
struct About {
    name: &'static str,
    description: &'static str,
    exports: Exports,
}

const WHOLE: About = About {
    name: PACKAGE_NAME,
    description: "craft: AI code review and code-quality skills for OpenCode 2.x.",
    exports: Exports {
        server: SERVER,
        tui: Some(TUI),
    },
};
/// The review plugin's: the whole package's name, without the promise of skills for writing code.
const REVIEW_ABOUT: About = About {
    description: "craft for OpenCode 2.x: AI code review, triage of review findings and audit of a whole project.",
    ..WHOLE
};
const DEVELOPER_ABOUT: About = About {
    name: "craft-opencode-developer",
    description: DEVELOPER_DESCRIPTION,
    exports: Exports {
        server: DEVELOPER_SERVER,
        tui: None,
    },
};

/// The package's own package.json, its keys in this order.
#[derive(Serialize)]
struct PackageJson<'a> {
    name: &'static str,
    version: &'a str,
    description: &'static str,
    license: &'static str,
    #[serde(rename = "type")]
    kind: &'static str,
    exports: &'a Exports,
    files: Vec<String>,
}

/// The package.json text: its entries, no dependencies and no scripts — 2.x refuses a git package that has a
/// `prepare`, and installs with scripts off anyway. `files` are the top-level names of what the package carries.
fn package_json(about: &About, files: &[String], version: &str) -> Result<String, String> {
    let top: BTreeSet<String> = files
        .iter()
        .map(|f| f.split('/').next().unwrap_or(f).to_owned())
        .collect();
    let json = PackageJson {
        name: about.name,
        version,
        description: about.description,
        license: "MIT",
        kind: "module",
        exports: &about.exports,
        files: top.into_iter().collect(),
    };
    serde_json::to_string_pretty(&json)
        .map(|text| format!("{text}\n"))
        .map_err(|e| format!("package.json: {e}"))
}

/// The release version, release-please's manifest's.
pub fn release_version(root: &Path) -> Result<String, String> {
    let file = RELEASED;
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

/// The layout `argv`'s `--plugin` names, if any, and `argv` without that option.
pub fn asked(argv: &[String]) -> Result<(Option<Lay>, Vec<String>), String> {
    split::asked(
        argv,
        &[("review", lay_review), ("developer", lay_developer)],
        &[("both", |root, into| {
            split::lay_both(root, into, [lay_review, lay_developer])
        })],
    )
}

/// The tag of a commit of the package, or of the two `plugins`' packages.
pub fn tag(root: &Path, plugins: bool) -> Result<String, String> {
    let mut version = release_version(root)?;
    if plugins {
        version = split::one_version(root, RELEASED, version)?;
    }
    Ok(format!("{TAG_PREFIX}{version}"))
}

/// The package laid out under `into`; its root.
pub fn lay(root: &Path, into: &Path) -> Result<PathBuf, String> {
    let files = package_files(root)?;
    super::output::lay(root, into, "opencode", |out| {
        write_package(root, out, &WHOLE, &files)
    })
}

/// The review plugin's package laid out under `into`; its root: beside its files the checkout's README and license,
/// which npm packs whatever `files` lists.
fn lay_review(root: &Path, into: &Path) -> Result<PathBuf, String> {
    let files = review_files(root)?;
    super::output::lay(root, into, REVIEW, |out| {
        for doc in ["README.md", "LICENSE"] {
            carry(root, out, doc)?;
        }
        write_package(root, out, &REVIEW_ABOUT, &files)
    })
}

/// The developer plugin's package laid out under `into`; its root: the skills it carries, its entry and what that
/// imports, and its README and license, which npm packs whatever `files` lists.
fn lay_developer(root: &Path, into: &Path) -> Result<PathBuf, String> {
    let entry = DEVELOPER_SERVER.trim_start_matches("./").to_owned();
    let mut parts = module_closure(root, &[entry])?;
    parts.extend(
        carried(root, DEVELOPER)?
            .iter()
            .map(|s| format!("{SKILLS}/{s}")),
    );
    super::output::lay(root, into, DEVELOPER, |out| {
        for part in &parts {
            carry(root, out, part)?;
        }
        split::lay_developer_docs(root, out)?;
        write_package_json(root, out, &DEVELOPER_ABOUT, &parts)?;
        split::holds_named_scripts(out)
    })
}

fn write_package(root: &Path, out: &Path, about: &About, files: &[String]) -> Result<(), String> {
    let checkout = checkout_of(root)?;
    let own = own_skills(root)?;
    for file in files {
        let to = out.join(file);
        if let Some(dir) = to.parent() {
            fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        copy_dereferenced(&checkout, &root.join(source_of(&own, file)), &to)?;
    }
    write_package_json(root, out, about, files)
}

fn write_package_json(
    root: &Path,
    out: &Path,
    about: &About,
    files: &[String],
) -> Result<(), String> {
    let json = package_json(about, files, &release_version(root)?)?;
    let at = out.join("package.json");
    fs::write(&at, json).map_err(|e| format!("{}: {e}", at.display()))
}

/// A module of `integrations/shared/` as Markdown names it, the name in the pattern's one group.
const MODULE: &str = r"(?-u:\b)(integrations/shared/[A-Za-z0-9_.-]+\.mjs)(?-u:\b)";
/// A shell script there, read the same way.
const SHELL: &str = r"(?-u:\b)(integrations/shared/[A-Za-z0-9_.-]+\.sh)(?-u:\b)";
/// `bin/craft`, under any directory (`$ROOT/bin/craft`): not a longer name, nor a path that goes on below it.
const LAUNCHER: &str =
    r"(?:^|[^A-Za-z0-9_.-])(bin/craft)(?:$|[^A-Za-z0-9_./-]|\.(?:$|[^A-Za-z0-9_]))";

/// The `integrations/shared/*.mjs` scripts the Markdown among `files` (relative to `root`) names, sorted: a shipped
/// skill, agent or command tells the model to run them.
pub fn scripts_named(root: &Path, files: &[String]) -> Result<Vec<String>, String> {
    names_read(root, files, &[MODULE])
}

/// Those scripts, `bin/craft` and the `integrations/shared/*.sh` it names: what a developer tree is held to. The other
/// trees and `check-js-scope` take modules from [`scripts_named`], so that one stays without these.
pub fn all_scripts_named(root: &Path, files: &[String]) -> Result<Vec<String>, String> {
    names_read(root, files, &[MODULE, SHELL, LAUNCHER])
}

/// What the Markdown among `files` names by any of `patterns`, sorted.
fn names_read(root: &Path, files: &[String], patterns: &[&str]) -> Result<Vec<String>, String> {
    let patterns: Vec<Regex> = patterns
        .iter()
        .map(|p| Regex::new(p).map_err(|e| e.to_string()))
        .collect::<Result<_, _>>()?;
    let mut named = BTreeSet::new();
    for f in files.iter().filter(|f| f.ends_with(".md")) {
        let text = crate::js::read(&root.join(f)).map_err(|e| format!("{f}: {e}"))?;
        for pattern in &patterns {
            named.extend(
                pattern
                    .captures_iter(&text)
                    .map(|c| c.extract::<1>().1[0].to_owned()),
            );
        }
    }
    Ok(named.into_iter().collect())
}

#[cfg(test)]
mod developer_tests;
#[cfg(test)]
pub(super) mod plugin_tests;
#[cfg(test)]
pub(super) mod tests;
