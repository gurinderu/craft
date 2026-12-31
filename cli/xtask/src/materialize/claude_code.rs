//! The Claude Code delivery without symlinks. integrations/claude-code reaches the shared skills/, integrations/shared/,
//! content/, integrations/claude-code/src/ and README.md through git symlinks; a clone made with core.symlinks=false
//! (the Windows default) holds one-line text files in their place, and the harness copies those into its plugin cache
//! as they are. So each release commits the delivery, every link dereferenced into real files, as the whole tree of
//! one commit on a branch of its own (`claude-code-plugin`), which the marketplace entry's `url` source names.
//!
//! `--lay <dir> --plugin review|developer` lays one of the two plugins the delivery splits into, by the marks of
//! `skills/deliveries.json` (realm @nick/craft, node #924). No release commits these trees yet, and `--plugin` with
//! `--branch` is refused.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use super::inputs::{checkout_of, copy_dereferenced, names};
use crate::js;
use crate::plugins::{DEVELOPER, REVIEW};
use crate::skills::{MANIFEST, SKILLS, deliveries};

pub const DELIVERY: &str = "integrations/claude-code";
/// craft's entry skill (realm @nick/craft, node #854): the checkout's `SKILL.md` there is a switch between hosts, and
/// the delivery carries only Claude Code's body, laid as its `SKILL.md`.
pub const ENTRY: &str = "skills/craft";
pub const ENTRY_BODY: &str = "skills/craft/claude-code.md";
/// The developer plugin's own description: it names no single skill, since those are to change (#924).
const DEVELOPER_DESCRIPTION: &str = "Skills for writing code: the Rust language and its ecosystem, Nix, and engineering practice in any language. Skills only — no agents, hooks or workflows.";
/// What the developer plugin's manifest takes from the delivery's as it stands: one version for both.
const SHARED_FIELDS: [&str; 4] = ["$schema", "version", "author", "license"];

type Lay = fn(&Path, &Path) -> Result<PathBuf, String>;

/// The layout `argv` asks for — the whole delivery, or the plugin `--plugin` names — and `argv` without that option.
pub fn asked(argv: &[String]) -> Result<(Lay, Vec<String>), String> {
    let mut rest = argv.to_vec();
    let Some(at) = argv.iter().step_by(2).position(|k| k == "--plugin") else {
        return Ok((lay, rest));
    };
    let option: Vec<String> = rest.drain(at * 2..argv.len().min(at * 2 + 2)).collect();
    if rest.iter().any(|a| a == "--branch") {
        return Err("--plugin goes with --lay <dir>, not --branch: the two plugins' trees are not published yet".to_owned());
    }
    match option.get(1).map(String::as_str) {
        Some("review") => Ok((lay_review, rest)),
        Some("developer") => Ok((lay_developer, rest)),
        _ => Err("--plugin takes review or developer".to_owned()),
    }
}

/// A copy of `root`'s Claude Code delivery under `into` with every symlink dereferenced, as an install from a clone
/// with symlinks lays it out: everything but the authored engines (`src/`, which ship built in `workflows/`), and the
/// entry skill holding Claude Code's body alone.
pub fn lay(root: &Path, into: &Path) -> Result<PathBuf, String> {
    super::output::lay(root, into, "claude-code", |copy| write_whole(root, copy))
}

/// The review plugin's tree: the whole delivery, its manifest included, less the skills only the developer plugin
/// carries.
pub fn lay_review(root: &Path, into: &Path) -> Result<PathBuf, String> {
    let carried = deliveries::carried(root, REVIEW)?;
    let developer = deliveries::carried(root, DEVELOPER)?;
    super::output::lay(root, into, REVIEW, |copy| {
        write_whole(root, copy)?;
        for skill in developer.iter().filter(|s| !carried.contains(s)) {
            let dir = copy.join(SKILLS).join(skill);
            fs::remove_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        Ok(())
    })
}

/// The developer plugin's tree: the skills it carries and a manifest of its own, nothing else.
pub fn lay_developer(root: &Path, into: &Path) -> Result<PathBuf, String> {
    let carried = deliveries::carried(root, DEVELOPER)?;
    let manifest = developer_manifest(root)?;
    super::output::lay(root, into, DEVELOPER, |copy| {
        let checkout = checkout_of(root)?;
        let (skills, meta) = (copy.join(SKILLS), copy.join(".claude-plugin"));
        for dir in [&skills, &meta] {
            fs::create_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        for skill in &carried {
            copy_dereferenced(
                &checkout,
                &root.join(SKILLS).join(skill),
                &skills.join(skill),
            )?;
        }
        let file = meta.join("plugin.json");
        fs::write(&file, &manifest).map_err(|e| format!("{}: {e}", file.display()))
    })
}

/// The developer plugin's manifest: its own name and description, and [`SHARED_FIELDS`] of the delivery's.
fn developer_manifest(root: &Path) -> Result<String, String> {
    let text = js::read(&root.join(MANIFEST)).map_err(|e| format!("{MANIFEST}: {e}"))?;
    let source: Value = serde_json::from_str(&text).map_err(|e| format!("{MANIFEST}: {e}"))?;
    let mut own = Map::new();
    own.insert("name".to_owned(), DEVELOPER.into());
    own.insert("description".to_owned(), DEVELOPER_DESCRIPTION.into());
    for field in SHARED_FIELDS {
        let value = source
            .get(field)
            .ok_or_else(|| format!("{MANIFEST}: no `{field}`"))?;
        own.insert(field.to_owned(), value.clone());
    }
    Ok(format!("{:#}\n", Value::Object(own)))
}

/// The whole delivery written into `copy`.
fn write_whole(root: &Path, copy: &Path) -> Result<(), String> {
    let delivery = root.join(DELIVERY);
    let checkout = checkout_of(root)?;
    for name in names(&delivery)? {
        if name != "src" {
            copy_dereferenced(&checkout, &delivery.join(&name), &copy.join(&name))?;
        }
    }
    lay_entry(&checkout, root, copy)
}

/// The copy's entry skill directory made to hold only `SKILL.md`, a copy of Claude Code's body.
fn lay_entry(checkout: &Path, root: &Path, copy: &Path) -> Result<(), String> {
    let dir = copy.join(ENTRY);
    if dir.exists() {
        fs::remove_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    copy_dereferenced(checkout, &root.join(ENTRY_BODY), &dir.join("SKILL.md"))
}
