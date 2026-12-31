//! What the trees of the two plugins craft splits into share on every host that lays them by the marks of
//! `skills/deliveries.json` (realm @nick/craft, node #924): the skills, the entry skill's one body, the developer
//! plugin whole, and the `--plugin` option of a host that also has a whole delivery to lay.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use super::inputs::{checkout_of, contained, copy_dereferenced};
use crate::js;
use crate::plugins::DEVELOPER;
use crate::skills::{SKILLS, deliveries};

/// craft's entry skill (realm @nick/craft, node #854): the checkout's `SKILL.md` there is a switch between hosts, and
/// a tree carries only its own host's body, laid as its `SKILL.md`.
const ENTRY: &str = "skills/craft";
/// The developer plugin's own description: it names no single skill, since those are to change (#924).
const DEVELOPER_DESCRIPTION: &str = "Skills for writing code: the Rust language and its ecosystem, Nix, and engineering practice in any language. Skills only — no agents, hooks or workflows.";

/// A host's manifest, as the developer plugin's is made from it.
pub struct Manifest {
    /// The host's manifest in the checkout.
    pub source: &'static str,
    /// Where the host reads it in a plugin.
    pub at: &'static str,
    /// What the developer plugin's takes from it as it stands: one version for both.
    pub shared: &'static [&'static str],
}

/// Lays a checkout's delivery, or one plugin of it, under a directory; its root.
pub type Lay = fn(&Path, &Path) -> Result<PathBuf, String>;

/// The layout `argv` asks for — `whole`, or the one of `plugins` its `--plugin` names — and `argv` without that option.
pub fn asked(
    argv: &[String],
    whole: Lay,
    plugins: &[(&str, Lay)],
) -> Result<(Lay, Vec<String>), String> {
    let mut rest = argv.to_vec();
    let Some(at) = argv.iter().step_by(2).position(|k| k == "--plugin") else {
        return Ok((whole, rest));
    };
    let option: Vec<String> = rest.drain(at * 2..argv.len().min(at * 2 + 2)).collect();
    if rest.iter().any(|a| a == "--branch") {
        return Err("--plugin goes with --lay <dir>, not --branch: the two plugins' trees are not published yet".to_owned());
    }
    let named = plugins
        .iter()
        .find(|(name, _)| option.get(1).is_some_and(|v| v == name));
    let Some((_, lay)) = named else {
        let known: Vec<&str> = plugins.iter().map(|(name, _)| *name).collect();
        return Err(format!("--plugin takes {}", known.join(" or ")));
    };
    Ok((*lay, rest))
}

/// The skills `plugin` carries, by marks that are the checkout's own.
pub fn carried(root: &Path, plugin: &str) -> Result<Vec<String>, String> {
    contained(&checkout_of(root)?, &root.join(deliveries::MARKS))?;
    deliveries::carried(root, plugin)
}

/// The checkout's `rel` copied to the same place in `copy`, its directories made.
pub fn carry(root: &Path, copy: &Path, rel: &str) -> Result<(), String> {
    let to = copy.join(rel);
    if let Some(dir) = to.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    copy_dereferenced(&checkout_of(root)?, &root.join(rel), &to)
}

/// The copy's entry skill directory made to hold only `SKILL.md`, a copy of the host's `body`.
pub fn lay_entry(root: &Path, copy: &Path, body: &str) -> Result<(), String> {
    let dir = copy.join(ENTRY);
    if dir.exists() {
        fs::remove_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    copy_dereferenced(&checkout_of(root)?, &root.join(body), &dir.join("SKILL.md"))
}

/// The developer plugin's tree: the skills it carries and a manifest of its own, nothing else.
pub fn lay_developer(root: &Path, into: &Path, manifest: &Manifest) -> Result<PathBuf, String> {
    let skills = carried(root, DEVELOPER)?;
    let own = developer_manifest(root, manifest)?;
    super::output::lay(root, into, DEVELOPER, |copy| {
        for skill in &skills {
            carry(root, copy, &format!("{SKILLS}/{skill}"))?;
        }
        let file = copy.join(manifest.at);
        if let Some(dir) = file.parent() {
            fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        fs::write(&file, &own).map_err(|e| format!("{}: {e}", file.display()))
    })
}

/// The developer plugin's manifest: its own name and description, and the shared fields of the host's.
fn developer_manifest(root: &Path, manifest: &Manifest) -> Result<String, String> {
    let from = manifest.source;
    let at = contained(&checkout_of(root)?, &root.join(from))?;
    let text = js::read(&at).map_err(|e| format!("{from}: {e}"))?;
    let source: Value = serde_json::from_str(&text).map_err(|e| format!("{from}: {e}"))?;
    let mut own = Map::new();
    own.insert("name".to_owned(), DEVELOPER.into());
    own.insert("description".to_owned(), DEVELOPER_DESCRIPTION.into());
    for field in manifest.shared {
        let value = source
            .get(field)
            .ok_or_else(|| format!("{from}: no `{field}`"))?;
        own.insert((*field).to_owned(), value.clone());
    }
    Ok(format!("{:#}\n", Value::Object(own)))
}
