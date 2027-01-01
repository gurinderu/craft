//! What the scan reads: the skills, agents and workflows the checkout ships, and the plugin's name.

use std::fs;
use std::io;
use std::path::Path;

use regex::Regex;

use super::{AGENTS, MANIFEST, Report, SKILLS, WORKFLOWS};
use crate::js;

/// The skills (directories holding a SKILL.md), the agents and the workflows' `meta.name`s; a directory that is gone
/// or yields nothing reported.
pub fn read(
    root: &Path,
    meta_name: &Regex,
    report: &mut Report,
) -> (Vec<String>, Vec<String>, Vec<String>) {
    let skills = listed(root, SKILLS, skills, report);
    let agents = listed(root, AGENTS, |d| names(d, ".md", true), report);
    let workflows = listed(root, WORKFLOWS, |d| workflow_names(d, meta_name), report);
    (skills, agents, workflows)
}

/// The skills under `dir`: its directories holding a SKILL.md, sorted.
pub fn skills(dir: &Path) -> io::Result<Vec<String>> {
    let mut all = names(dir, "", false)?;
    all.retain(|d| dir.join(d).join("SKILL.md").exists());
    Ok(all)
}

/// The names in `dir` ending in `suffix`, the suffix cut when `cut`, sorted.
pub fn names(dir: &Path, suffix: &str, cut: bool) -> io::Result<Vec<String>> {
    let mut out = Vec::new();
    for entry in fs::read_dir(dir)? {
        let name = entry?.file_name().to_string_lossy().into_owned();
        if let Some(stem) = name.strip_suffix(suffix) {
            out.push(if cut { stem.to_owned() } else { name.clone() });
        }
    }
    out.sort();
    Ok(out)
}

/// Each directory's entries, by `list`; a directory that is gone or yields nothing is a misconfiguration, not a
/// pass: with zero inputs every loop is a no-op, the most permissive outcome from a checker that understood nothing.
fn listed(
    root: &Path,
    dir: &str,
    list: impl Fn(&Path) -> io::Result<Vec<String>>,
    report: &mut Report,
) -> Vec<String> {
    match list(&root.join(dir)) {
        Ok(found) if found.is_empty() => {
            report.fail(
                &format!("{dir}/"),
                ["no entries found — nothing was checked (this is a misconfiguration, not a pass)".to_owned()],
            );
            found
        }
        Ok(found) => found,
        Err(e) => {
            report.fail(&format!("{dir}/"), [format!("cannot be read: {e}")]);
            Vec::new()
        }
    }
}

/// Every workflow's `meta.name`: the first `name: '<id>'` in each script.
pub fn workflow_names(dir: &Path, meta_name: &Regex) -> io::Result<Vec<String>> {
    let mut out = Vec::new();
    for f in names(dir, ".js", false)? {
        let src = js::read(&dir.join(&f))?;
        if let Some(name) = meta_name.captures(&src).and_then(|m| m.get(1)) {
            out.push(name.as_str().to_owned());
        }
    }
    Ok(out)
}

/// The plugin's name from its manifest, empty when it has none.
pub fn plugin_name(root: &Path) -> String {
    plugin_field(root, "name")
}

/// The string `field` of the plugin's manifest, empty when it has none.
pub fn plugin_field(root: &Path, field: &str) -> String {
    let manifest = js::read(&root.join(MANIFEST)).ok();
    let value = manifest.and_then(|m| serde_json::from_str::<serde_json::Value>(&m).ok());
    let text = value
        .as_ref()
        .and_then(|v| v.get(field))
        .and_then(|n| n.as_str());
    text.unwrap_or_default().to_owned()
}
