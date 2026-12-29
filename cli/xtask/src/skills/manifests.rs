//! Agreement of the plugin manifests (realm @nick/craft, nodes #924, #1097).

use std::path::Path;

use serde_json::Value;

use super::scan::Scan;
use super::{MANIFEST, Report};
use crate::plugins::PLUGINS;

pub const CODEX: &str = ".codex-plugin/plugin.json";
pub const MARKETPLACES: [&str; 2] = [
    ".claude-plugin/marketplace.json",
    ".agents/plugins/marketplace.json",
];

fn name(of: &Value) -> &str {
    of.get("name").and_then(Value::as_str).unwrap_or_default()
}

fn delivery_source(rel: &str, entry: &Value) -> bool {
    let source = &entry["source"];
    match rel {
        ".claude-plugin/marketplace.json" => {
            source["source"] == "url"
                && source["url"] == "https://github.com/gurinderu/craft.git"
                && source["ref"] == "claude-code-plugin"
        }
        ".agents/plugins/marketplace.json" => source["source"] == "local" && source["path"] == ".",
        _ => false,
    }
}

pub fn problems(rel: &str, src: &str, shipped: &str) -> Vec<String> {
    let manifest: Value = match serde_json::from_str(src) {
        Ok(manifest) => manifest,
        Err(e) => return vec![format!("not JSON: {e}")],
    };
    let names: Vec<&str> = if rel == CODEX {
        vec![name(&manifest)]
    } else {
        manifest
            .get("plugins")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|entry| delivery_source(rel, entry))
            .map(name)
            .collect()
    };
    // An invalid Claude Code name is reported by the inventory check.
    if PLUGINS.contains(&shipped) && (names.is_empty() || names.iter().any(|name| *name != shipped))
    {
        return vec![format!(
            "does not name the plugin `{shipped}`, which {MANIFEST} ships"
        )];
    }
    Vec::new()
}

pub fn check(scan: &Scan<'_>, report: &mut Report) {
    for rel in [CODEX].into_iter().chain(MARKETPLACES) {
        if let Some(src) = scan.read(Path::new(rel), rel, report) {
            report.fail(rel, problems(rel, &src, &scan.launch.plugin));
        }
    }
}
