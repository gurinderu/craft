//! The hosts' shipped JavaScript, TypeScript and shell: every script under each of [`ROOTS`] that may name a skill,
//! a test (`*.test.*`), a fixture, a tool configuration and an installed package left out. The built engines
//! (`integrations/claude-code/workflows/`) are read as their sources in `integrations/claude-code/src/` and the
//! `integrations/shared/` modules they bundle, never twice; a symbolic link is not followed, so the delivery's nested
//! projections of those sources are not read again either.

use std::fs;
use std::path::Path;

use super::named::may_reference_js;
use crate::js_boundary::is_script;

/// Where each host's shipped scripts are, relative to the checkout.
pub const ROOTS: [&str; 4] = [
    "integrations/shared",
    "integrations/claude-code/src",
    "integrations/opencode/plugin",
    "integrations/pi",
];
/// Directories that hold no shipped code.
const LEFT_OUT: [&str; 3] = ["node_modules", "fixtures", "config"];

/// One script's text, with its path relative to the checkout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Script {
    pub file: String,
    pub text: String,
}

/// Every shipped script under [`ROOTS`] that may name a skill ([`may_reference_js`]), sorted by path; a root that holds no script is
/// a misconfiguration, not a pass.
pub fn scripts(root: &Path, skills: &[String]) -> Result<Vec<Script>, String> {
    let mut out = Vec::new();
    for dir in ROOTS {
        let mut found = Vec::new();
        walk(root, dir, &mut found)?;
        if found.is_empty() {
            return Err(format!(
                "{dir}/: no scripts found — nothing was checked (this is a misconfiguration, not a pass)"
            ));
        }
        out.extend(found);
    }
    out.retain(|s: &Script| may_reference_js(&s.text, skills));
    out.sort_by(|a, b| a.file.cmp(&b.file));
    Ok(out)
}

fn walk(root: &Path, rel: &str, out: &mut Vec<Script>) -> Result<(), String> {
    let entries =
        fs::read_dir(root.join(rel)).map_err(|e| format!("{rel}/: cannot be read: {e}"))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("{rel}/: {e}"))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = format!("{rel}/{name}");
        let kind = entry.file_type().map_err(|e| format!("{path}: {e}"))?;
        if kind.is_dir() {
            if !LEFT_OUT.contains(&name.as_str()) {
                walk(root, &path, out)?;
            }
        } else if kind.is_file()
            && (is_script(&name) || name.ends_with(".sh"))
            && !name.contains(".test.")
        {
            let text = fs::read_to_string(entry.path())
                .map_err(|e| format!("{path}: cannot be read: {e}"))?;
            out.push(Script { file: path, text });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
