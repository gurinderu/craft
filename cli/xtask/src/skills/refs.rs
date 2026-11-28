//! The references a body carries: `craft:<slug>` cross-references, `<plugin>:<slug>` references to a plugin craft
//! must stay decoupled from, a manifest's dependencies on one, and relative Markdown links.

use std::collections::BTreeSet;

use regex::Regex;
use serde_json::Value;

use crate::js;

/// Plugins craft must stay decoupled from: craft declares no plugin dependencies and names no other plugin's skills.
pub const FOREIGN: [&str; 1] = ["superpowers"];

pub struct Refs {
    craft: Regex,
    plugin: Regex,
    link: Regex,
    scheme: Regex,
}

impl Refs {
    pub fn new() -> Result<Self, regex::Error> {
        Ok(Self {
            craft: Regex::new(r"craft:([a-z][a-z0-9-]*)")?,
            // JavaScript's `\b` is ASCII.
            plugin: Regex::new(r"(?-u:\b)([a-z][a-z0-9-]*):([a-z][a-z0-9-]*)")?,
            link: Regex::new(r"\]\(([^)]+?)\)")?,
            scheme: Regex::new(r"(?i)\A[a-z][a-z0-9+.-]*:")?,
        })
    }

    /// Every `craft:<slug>` in `text`, the slugs.
    pub fn craft(&self, text: &str) -> BTreeSet<String> {
        self.craft
            .captures_iter(text)
            .filter_map(|m| m.get(1).map(|s| s.as_str().to_owned()))
            .collect()
    }

    /// Every `<plugin>:<slug>` to a plugin in `foreign`, sorted, each once.
    pub fn foreign(&self, text: &str, foreign: &[&str]) -> Vec<String> {
        let found: BTreeSet<String> = self
            .plugin
            .captures_iter(text)
            .filter(|m| m.get(1).is_some_and(|p| foreign.contains(&p.as_str())))
            .filter_map(|m| m.get(0).map(|r| r.as_str().to_owned()))
            .collect();
        found.into_iter().collect()
    }

    /// The relative Markdown link targets in `text` — `foo.md`, `sub/foo.md` inside `](…)`, an `#anchor` cut —
    /// sorted, each once; a URL (a scheme), an absolute path and a target that is no `.md` are left out.
    pub fn md_links(&self, text: &str) -> Vec<String> {
        let found: BTreeSet<String> = self
            .link
            .captures_iter(text)
            .filter_map(|m| m.get(1))
            .map(|t| {
                let t = js::trim(t.as_str());
                js::trim(t.split('#').next().unwrap_or_default()).to_owned()
            })
            .filter(|t| {
                !t.is_empty()
                    && !t.starts_with('/')
                    && !self.scheme.is_match(t)
                    && t.ends_with(".md")
            })
            .collect();
        found.into_iter().collect()
    }
}

/// Which of `refs` are not in `known`, sorted.
pub fn unresolved(refs: &BTreeSet<String>, known: &BTreeSet<String>) -> Vec<String> {
    refs.difference(known).cloned().collect()
}

/// A dependency's text as JavaScript's `String(d)` gives it, for the values a manifest holds.
fn text_of(d: &Value) -> String {
    match d {
        Value::String(s) => s.clone(),
        Value::Array(items) => items.iter().map(text_of).collect::<Vec<_>>().join(","),
        Value::Object(_) => "[object Object]".to_owned(),
        Value::Null | Value::Bool(_) | Value::Number(_) => d.to_string(),
    }
}

/// A `dependencies` value's entries: an array's items, or any other set value as the one dependency it names — a
/// bare string is one dependency, as JavaScript's `flatMap` took a marketplace entry's.
fn entries(v: Option<&Value>) -> Vec<Value> {
    match v {
        Some(Value::Array(items)) => items.clone(),
        None | Some(Value::Null | Value::Bool(false)) => Vec::new(),
        Some(Value::String(s)) if s.is_empty() => Vec::new(),
        Some(other) => vec![other.clone()],
    }
}

/// The entries of a manifest's `dependencies` and of each of its `plugins`' `dependencies` whose plugin — the name
/// before any `@marketplace` — is in `foreign`, sorted. A dependency is `name` or `name@marketplace`, not the body's
/// `name:slug`, so this is a check of its own.
pub fn foreign_dependencies(manifest: &Value, foreign: &[&str]) -> Vec<String> {
    let plugins = manifest.get("plugins").and_then(Value::as_array);
    let mut deps = entries(manifest.get("dependencies"));
    for plugin in plugins.into_iter().flatten() {
        deps.extend(entries(plugin.get("dependencies")));
    }
    let mut out: Vec<String> = deps
        .iter()
        .map(text_of)
        .filter(|d| foreign.contains(&d.split('@').next().unwrap_or_default()))
        .collect();
    out.sort();
    out
}
