//! What the trees of the two plugins craft splits into share on every host that lays them by the marks of
//! `skills/deliveries.json` (realm @nick/craft, node #924): the skills, the entry skill's one body, the `--plugin`
//! option of a host that also has a whole delivery to lay, the developer plugin's README and license, that plugin whole
//! where it is these, skills and a manifest alone — OpenCode's has an entry too and is laid in `opencode` —, and the
//! refusal of a developer tree whose skill names a script it lacks.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use super::inputs::{checkout_of, contained, copy_dereferenced, names};
use super::opencode::{all_scripts_named, files_under};
use crate::js;
use crate::plugins::DEVELOPER;
use crate::skills::{DEVELOPER_README, SKILLS, deliveries};

/// craft's entry skill (realm @nick/craft, node #854): the checkout's `SKILL.md` there is a switch between hosts, and
/// a tree carries only its own host's body, laid as its `SKILL.md`.
const ENTRY: &str = "skills/craft";
/// The developer plugin's own description: it names no single skill, since those are to change (#924).
pub const DEVELOPER_DESCRIPTION: &str = "Skills for writing code: the Rust language and its ecosystem, Nix, and engineering practice in any language. Skills only — no agents, hooks or workflows.";

/// What every host's developer tree holds at its root beside its own: the file of the checkout, and its name there.
const DEVELOPER_DOCS: [(&str, &str); 2] = [(DEVELOPER_README, "README.md"), ("LICENSE", "LICENSE")];

/// A host's manifest, as the developer plugin's is made from it.
pub struct Manifest {
    /// The host's manifest in the checkout.
    pub source: &'static str,
    /// Where the host reads it in a plugin.
    pub at: &'static str,
    /// What the developer plugin's takes from it as it stands: one version for both.
    pub shared: &'static [&'static str],
    /// Whether the host reads in it where the plugin's skills are: the developer plugin's says where its own tree has
    /// them, whatever the host's says of the checkout.
    pub names_skills: bool,
}

/// Lays a checkout's delivery, or one plugin of it, under a directory; its root.
pub type Lay = fn(&Path, &Path) -> Result<PathBuf, String>;

/// The layout `argv` asks for — `whole`, or the plugin's its `--plugin` names — and `argv` without that option.
pub fn asked(
    argv: &[String],
    whole: Lay,
    review: Lay,
    developer: Lay,
) -> Result<(Lay, Vec<String>), String> {
    let mut rest = argv.to_vec();
    let Some(at) = argv.iter().step_by(2).position(|k| k == "--plugin") else {
        return Ok((whole, rest));
    };
    let option: Vec<String> = rest.drain(at * 2..argv.len().min(at * 2 + 2)).collect();
    if rest.iter().any(|a| a == "--branch") {
        return Err("--plugin goes with --lay <dir>, not --branch: the two plugins' trees are not published yet".to_owned());
    }
    match option.get(1).map(String::as_str) {
        Some("review") => Ok((review, rest)),
        Some("developer") => Ok((developer, rest)),
        _ => Err("--plugin takes review or developer".to_owned()),
    }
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

/// The developer plugin's README and license laid at the root of `copy`.
pub fn lay_developer_docs(root: &Path, copy: &Path) -> Result<(), String> {
    let checkout = checkout_of(root)?;
    for (from, to) in DEVELOPER_DOCS {
        copy_dereferenced(&checkout, &root.join(from), &copy.join(to))?;
    }
    Ok(())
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

/// The developer plugin's tree: the skills it carries, a manifest and a README of its own and the license, nothing else.
pub fn lay_developer(root: &Path, into: &Path, manifest: &Manifest) -> Result<PathBuf, String> {
    let skills = carried(root, DEVELOPER)?;
    let own = developer_manifest(root, manifest)?;
    super::output::lay(root, into, DEVELOPER, |copy| {
        for skill in &skills {
            carry(root, copy, &format!("{SKILLS}/{skill}"))?;
        }
        lay_developer_docs(root, copy)?;
        let file = copy.join(manifest.at);
        if let Some(dir) = file.parent() {
            fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        fs::write(&file, &own).map_err(|e| format!("{}: {e}", file.display()))?;
        holds_named_scripts(copy)
    })
}

/// Refused while a skill of the developer tree `copy` names `bin/craft`, or an `.mjs` or `.sh` of
/// `integrations/shared/`, that it does not hold: a session would be told to run what is not there.
pub fn holds_named_scripts(copy: &Path) -> Result<(), String> {
    let mut absent = Vec::new();
    for skill in names(&copy.join(SKILLS))? {
        let mut files = Vec::new();
        files_under(copy, &format!("{SKILLS}/{skill}"), &mut files)?;
        for script in all_scripts_named(copy, &files)? {
            if !copy.join(&script).is_file() {
                absent.push(format!(
                    "skill `{skill}` names {script}, which the {DEVELOPER} tree does not hold"
                ));
            }
        }
    }
    if absent.is_empty() {
        Ok(())
    } else {
        Err(absent.join("; "))
    }
}

/// The developer plugin's manifest: its own name, description and skills directory, and the shared fields of the host's.
fn developer_manifest(root: &Path, manifest: &Manifest) -> Result<String, String> {
    let from = manifest.source;
    let at = contained(&checkout_of(root)?, &root.join(from))?;
    let text = js::read(&at).map_err(|e| format!("{from}: {e}"))?;
    let source: Value = serde_json::from_str(&text).map_err(|e| format!("{from}: {e}"))?;
    let mut own = Map::new();
    own.insert("name".to_owned(), DEVELOPER.into());
    own.insert("description".to_owned(), DEVELOPER_DESCRIPTION.into());
    if manifest.names_skills {
        own.insert("skills".to_owned(), format!("./{SKILLS}/").into());
    }
    for field in manifest.shared {
        let value = source
            .get(field)
            .ok_or_else(|| format!("{from}: no `{field}`"))?;
        own.insert((*field).to_owned(), value.clone());
    }
    Ok(format!("{:#}\n", Value::Object(own)))
}
