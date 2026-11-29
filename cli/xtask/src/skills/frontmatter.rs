//! A Markdown file's YAML frontmatter, read as far as this collection writes it — top-level keys with inline scalars
//! (`name: foo`, `tools: ["Read"]`) or folded and literal block scalars (`description: >-` and indented lines) —
//! and each skill's and agent's frontmatter linted. Not a YAML parser.

use std::collections::BTreeMap;

use regex::Regex;

use crate::js;

/// Each top-level key with its value collapsed to one line.
pub type Keys = BTreeMap<String, String>;

/// Anthropic's documented limits: `name` at most 64 characters, `description` at most 1024, and a SKILL.md body kept
/// under about 500 lines for progressive disclosure. Characters as JavaScript counts them, UTF-16 units.
pub const NAME_MAX: usize = 64;
pub const DESC_MAX: usize = 1024;
pub const BODY_MAX_LINES: usize = 500;

/// Agents that pin no model in their frontmatter, each with its reason: every launch of them names its own.
pub const MODEL_PER_CALL: [(&str, &str); 2] = [
    (
        "engine-service",
        "the engines launch it for steps on different models, and each launch passes its own (integrations/shared/service-agent.mjs)",
    ),
    (
        "review-task",
        "the review driver launches it for tasks on different models, each with the model the binary names (integrations/shared/cli-review-task.mjs)",
    ),
];

pub struct Frontmatter {
    block: Regex,
    key: Regex,
    space: Regex,
}

impl Frontmatter {
    pub fn new() -> Result<Self, regex::Error> {
        Ok(Self {
            block: Regex::new(r"\A---\r?\n((?s:.)*?)\r?\n---")?,
            // JavaScript's `.` stops at \r, U+2028 and U+2029 as well as \n.
            key: Regex::new(r"\A([A-Za-z][A-Za-z0-9_-]*):([^\r\n\x{2028}\x{2029}]*)\z")?,
            space: Regex::new(&format!("{}+", js::SPACE))?,
        })
    }

    /// The frontmatter's keys, `None` when the file does not open with a frontmatter block. A line before the first
    /// key belongs to no key; an indented line continues the key above it.
    pub fn parse(&self, src: &str) -> Option<Keys> {
        let block = self.block.captures(src)?.get(1)?.as_str();
        let mut keys = Keys::new();
        let mut current: Option<(String, Vec<&str>)> = None;
        for line in block.split('\n') {
            let line = line.strip_suffix('\r').unwrap_or(line);
            if let Some(m) = self.key.captures(line) {
                self.flush(current.take(), &mut keys);
                let name = m.get(1).map_or("", |n| n.as_str()).to_owned();
                let inline = js::trim(m.get(2).map_or("", |v| v.as_str()));
                let parts = if inline.is_empty() || is_block_indicator(inline) {
                    Vec::new()
                } else {
                    vec![inline]
                };
                current = Some((name, parts));
            } else if let Some((_, parts)) = &mut current {
                parts.push(js::trim(line));
            }
        }
        self.flush(current, &mut keys);
        Some(keys)
    }

    fn flush(&self, current: Option<(String, Vec<&str>)>, keys: &mut Keys) {
        if let Some((name, parts)) = current {
            let joined = parts.join(" ");
            let value = js::trim(&self.space.replace_all(&joined, " ")).to_owned();
            keys.insert(name, value);
        }
    }
}

/// A bare block indicator: `|` or `>`, with an optional `+` or `-`.
fn is_block_indicator(v: &str) -> bool {
    let v = v.strip_prefix(['|', '>']);
    v.is_some_and(|rest| rest.is_empty() || rest == "+" || rest == "-")
}

/// What is wrong with a frontmatter's `name` and `description`; `owner` names what `name` must equal.
fn name_and_description(keys: &Keys, id: &str, owner: &str) -> Vec<String> {
    let mut errs = Vec::new();
    match keys.get("name").filter(|n| !n.is_empty()) {
        None => errs.push("missing name".to_owned()),
        Some(name) if name != id => errs.push(format!("name \"{name}\" != {owner} \"{id}\"")),
        Some(name) if js::length(name) > NAME_MAX => errs.push(format!(
            "name too long ({} > {NAME_MAX} chars)",
            js::length(name)
        )),
        Some(_) => {}
    }
    match keys.get("description").filter(|d| !d.is_empty()) {
        None => errs.push("missing/empty description".to_owned()),
        Some(desc) if js::length(desc) > DESC_MAX => errs.push(format!(
            "description too long ({} > {DESC_MAX} chars)",
            js::length(desc)
        )),
        Some(_) => {}
    }
    errs
}

/// One skill's frontmatter; `dir` is its directory's name, its id.
pub fn lint_skill(dir: &str, keys: Option<&Keys>) -> Vec<String> {
    keys.map_or_else(
        || vec!["no frontmatter block".to_owned()],
        |k| name_and_description(k, dir, "dir"),
    )
}

/// One agent's frontmatter; `base` is its file's name without `.md`, its id.
pub fn lint_agent(base: &str, keys: Option<&Keys>) -> Vec<String> {
    let Some(keys) = keys else {
        return vec!["no frontmatter block".to_owned()];
    };
    let mut errs = name_and_description(keys, base, "file");
    let set = |k: &str| keys.get(k).is_some_and(|v| !v.is_empty());
    if !set("tools") {
        errs.push("missing tools".to_owned());
    }
    if !set("model") && !MODEL_PER_CALL.iter().any(|(a, _)| *a == base) {
        errs.push("missing model".to_owned());
    }
    errs
}
