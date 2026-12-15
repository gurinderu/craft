//! A plugin agent sees the skill listing and can load a skill only when its `tools` hold `Skill`; `${CLAUDE_PLUGIN_ROOT}`
//! in its body is substituted (Claude Code 2.1.319, observed in the binary). So an agent without `Skill` that is told
//! to "load the rust-review skill" never reads its rubric. Each skill such a body names must be named by its file,
//! and every plugin path the body names must exist (realm @nick/craft, node #599).

use std::collections::BTreeSet;
use std::path::Path;

use regex::Regex;

use crate::js;

const ROOT_VAR: &str = "${CLAUDE_PLUGIN_ROOT}/";
/// The plugins whose prefix names a skill: today's `craft`, and the two it splits into (realm @nick/craft, node #924).
const PLUGINS: [&str; 3] = ["craft", "craft-review", "craft-developer"];

pub struct Access {
    skill_tool: Regex,
    plugin_path: Regex,
}

impl Access {
    pub fn new() -> Result<Self, regex::Error> {
        Ok(Self {
            skill_tool: Regex::new(r"(?:^|[^A-Za-z])Skill(?:[^A-Za-z]|$)")?,
            plugin_path: Regex::new(&format!(
                r#"\$\{{CLAUDE_PLUGIN_ROOT\}}/([^`'"),{}]+)"#,
                js::SPACE
            ))?,
        })
    }

    /// Whether the frontmatter `tools` value, a list or a comma string, holds the Skill tool.
    pub fn has_skill_tool(&self, tools: &str) -> bool {
        self.skill_tool.is_match(tools)
    }

    /// Every literal `${CLAUDE_PLUGIN_ROOT}/<path>` in a body, sorted, a template (`<name>`) left out.
    pub fn plugin_paths(&self, body: &str) -> Vec<String> {
        let found: BTreeSet<String> = self
            .plugin_path
            .captures_iter(body)
            .filter_map(|m| m.get(1).map(|p| p.as_str().to_owned()))
            .filter(|p| !p.contains('<'))
            .collect();
        found.into_iter().collect()
    }

    /// Why an agent without the Skill tool cannot reach the skills its body names, empty when it can: `body` its file
    /// with the frontmatter cut, `tools` its `tools`, `skills` the plugin's, `roots` where a plugin path may be — the
    /// Claude Code delivery, then the checkout root whose `skills/` the delivery links.
    pub fn problems(
        &self,
        body: &str,
        tools: &str,
        skills: &[String],
        roots: &[&Path],
    ) -> Vec<String> {
        let named = self.plugin_paths(body);
        let mut out: Vec<String> = named
            .iter()
            .filter(|rel| !roots.iter().any(|root| js::join(root, rel).exists()))
            .map(|rel| format!("{ROOT_VAR}{rel} does not exist in the plugin"))
            .collect();
        if self.has_skill_tool(tools) {
            return out;
        }
        out.extend(
            named_skills(body, skills)
                .into_iter()
                .filter(|s| !named.contains(&format!("skills/{s}/SKILL.md")))
                .map(|s| {
                    format!("names the {s} skill but has no Skill tool and no {ROOT_VAR}skills/{s}/SKILL.md path")
                }),
        );
        out
    }
}

/// The skills of `skills` a body names, sorted: `<plugin>:<s>` for each of [`PLUGINS`], `<s>` (backticked or bare) followed by "skill", or a
/// backticked `<s>` alone — a list of skills ("the domain skills (`nix-flakes`, `nixos`)") names each.
pub fn named_skills(body: &str, skills: &[String]) -> Vec<String> {
    let mut out: Vec<String> = skills
        .iter()
        .filter(|s| names_skill(body.as_bytes(), s.as_bytes()))
        .cloned()
        .collect();
    out.sort();
    out
}

/// Whether `text` may name a skill in any form [`named_skills`] or a path reads, in any case: it holds `skill`, a
/// backtick or a plugin's prefix. A text that holds none of them names no skill, so a reader may pass it over unread.
pub fn may_name(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower.contains("skill")
        || lower.contains('`')
        || PLUGINS.iter().any(|p| lower.contains(&format!("{p}:")))
}

fn is_name_byte(c: Option<&u8>) -> bool {
    c.is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-')
}

/// Every index `needle` starts at in `body`, overlapping ones included.
fn indexes_of<'a>(body: &'a [u8], needle: &'a [u8]) -> impl Iterator<Item = usize> + 'a {
    (0..body.len()).filter(move |&i| body.get(i..).is_some_and(|rest| rest.starts_with(needle)))
}

fn names_skill(body: &[u8], s: &[u8]) -> bool {
    let quoted = [b"`", s, b"`"].concat();
    if indexes_of(body, &quoted).next().is_some() {
        return true;
    }
    for plugin in PLUGINS {
        let prefixed = [plugin.as_bytes(), b":", s].concat();
        // Before it, no letter of any case, digit, `-` or `_`: `Xcraft:` and `my_craft:` are other names.
        let word = |c: &u8| c.is_ascii_alphanumeric() || *c == b'-' || *c == b'_';
        let bounded = |i: usize| {
            (i == 0 || !body.get(i - 1).is_some_and(word))
                && !is_name_byte(body.get(i + prefixed.len()))
        };
        if indexes_of(body, &prefixed).any(bounded) {
            return true;
        }
    }
    indexes_of(body, s).any(|i| skill_word_at(body, s, i))
}

/// Whether the name at `i` reads as "<s> skill": no name character right before it (a backtick is none), an
/// optional backtick and `'s` after it, then " skill".
fn skill_word_at(body: &[u8], s: &[u8], i: usize) -> bool {
    if i > 0 && is_name_byte(body.get(i - 1)) {
        return false;
    }
    let mut end = i + s.len();
    if body.get(end) == Some(&b'`') {
        end += 1;
    }
    let at = |end: usize, what: &[u8]| body.get(end..).is_some_and(|r| r.starts_with(what));
    if at(end, b"'s") {
        end += 2;
    }
    at(end, b" skill")
}
