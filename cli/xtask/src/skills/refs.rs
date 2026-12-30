//! The references a body carries: cross-references under one of craft's prefixes (`craft:<slug>`), such a prefix with
//! no literal name after it (`craft:{engine}`), one of craft's plugins before its marketplace (`craft@craft`),
//! `<plugin>:<slug>` references to a plugin craft must stay decoupled from, a manifest's dependencies on one, and relative Markdown links.

use std::collections::BTreeSet;
use std::fmt;

use regex::Regex;
use serde_json::Value;

use crate::js;
use crate::plugins::{self, MARKETPLACE};

/// Plugins craft must stay decoupled from: craft declares no plugin dependencies and names no other plugin's skills.
pub const FOREIGN: [&str; 1] = ["superpowers"];

/// One reference to a skill, an agent or a workflow of craft's, as written: `<plugin>:<slug>`. Of an open prefix
/// ([`Refs::open`]) `slug` is what stands in the name's place, nothing included; of an install command's plugin
/// ([`Refs::installed`]) it is the marketplace, after an `@`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Ref {
    pub plugin: String,
    pub sign: char,
    pub slug: String,
}

impl fmt::Display for Ref {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}{}", self.plugin, self.sign, self.slug)
    }
}

pub struct Refs {
    own: Regex,
    prefix: Regex,
    installed: Regex,
    plugin: Regex,
    link: Regex,
    scheme: Regex,
}

impl Refs {
    pub fn new() -> Result<Self, regex::Error> {
        // Before the prefix no character of a name, so `my-craft:` stays another plugin's — but a line-break
        // escape in a script's source (`\ncraft:x`) is not the name's, nor are the underscores of emphasis
        // (`_craft:x_`) with no name before them.
        let plugin = format!(
            r"(?:^|[^A-Za-z0-9_-]|\\[nrt])_*({})",
            plugins::alternatives()
        );
        let prefix = format!("{plugin}:");
        Ok(Self {
            own: Regex::new(&format!("{prefix}([a-z][a-z0-9-]*)"))?,
            prefix: Regex::new(&prefix)?,
            installed: Regex::new(&format!("{plugin}@{MARKETPLACE}"))?,
            // JavaScript's `\b` is ASCII.
            plugin: Regex::new(r"(?-u:\b)([a-z][a-z0-9-]*):([a-z][a-z0-9-]*)")?,
            link: Regex::new(r"\]\(([^)]+?)\)")?,
            scheme: Regex::new(r"(?i)\A[a-z][a-z0-9+.-]*:")?,
        })
    }

    /// Every reference in `text` under one of craft's own prefixes, each once.
    pub fn own(&self, text: &str) -> BTreeSet<Ref> {
        self.own
            .captures_iter(text)
            .map(|m| Ref {
                plugin: m[1].to_owned(),
                sign: ':',
                slug: m[2].to_owned(),
            })
            .collect()
    }

    /// Every one of craft's own prefixes in `text` with no literal name after it, each once, with what stands there up
    /// to a space, a quote, a slash or the punctuation of a sentence: a template (`craft:{engine}`), a placeholder
    /// (`craft:<name>`), nothing (`"craft:"`). One before a space opens a log line (`craft: a message`), and
    /// `craft::` is a Rust path.
    pub fn open(&self, text: &str) -> BTreeSet<Ref> {
        let named = |c: char| c.is_ascii_lowercase() || c.is_whitespace() || c == ':';
        let end = |c: char| c.is_whitespace() || "`'\"/,;)".contains(c);
        self.prefix
            .captures_iter(text)
            .filter_map(|m| {
                let rest = text.get(m.get(0)?.end()..)?;
                (!rest.starts_with(named)).then(|| Ref {
                    plugin: m[1].to_owned(),
                    sign: ':',
                    slug: rest.split(end).next().unwrap_or_default().to_owned(),
                })
            })
            .collect()
    }

    /// Every one of craft's plugins `text` names before craft's marketplace, as an install command does
    /// (`craft@craft`), each once. A longer name there, or a domain's, is another marketplace or an address.
    pub fn installed(&self, text: &str) -> BTreeSet<Ref> {
        let longer = |c: char| c.is_ascii_alphanumeric() || c == '-';
        self.installed
            .captures_iter(text)
            .filter_map(|m| {
                let rest = text.get(m.get(0)?.end()..)?.trim_start_matches('_');
                let rest = rest.strip_prefix('.').unwrap_or(rest);
                (!rest.starts_with(longer)).then(|| Ref {
                    plugin: m[1].to_owned(),
                    sign: '@',
                    slug: MARKETPLACE.to_owned(),
                })
            })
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
