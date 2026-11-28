//! `cargo xtask check-skills`: the collection's authored config holds together. Every skill and agent has a valid
//! frontmatter whose `name` is its directory's or file's; every `craft:<slug>` in a skill, an agent or an authored
//! engine resolves to a skill, agent or workflow; no body or manifest names a plugin craft must stay decoupled from;
//! every relative `.md` link in a skill resolves; a body names this plugin's workflows and agents to launch under the
//! plugin prefix (realm @nick/craft, node #83); an agent without the Skill tool reaches each skill it names by its
//! file (#599). Catches what the unit tests cannot: a renamed skill leaving a dangling pointer, or a new skill shipped
//! with a malformed or empty description.

use std::collections::BTreeSet;
use std::fs;
use std::io::{self, Write};
use std::path::Path;

use regex::Regex;

use crate::checks::no_arguments;
use crate::cli::{FAILED, PASSED};
use crate::js;

mod access;
mod frontmatter;
mod launch;
mod refs;
mod scan;

pub const NAME: &str = "check-skills";

pub const SKILLS: &str = "skills";
pub const AGENTS: &str = "integrations/claude-code/agents";
pub const WORKFLOWS: &str = "integrations/claude-code/workflows";
const MANIFEST: &str = "integrations/claude-code/.claude-plugin/plugin.json";

/// The patterns the scan reads with, compiled once.
pub struct Patterns {
    pub frontmatter: frontmatter::Frontmatter,
    pub refs: refs::Refs,
    pub access: access::Access,
    pub prose: Regex,
    pub strip: Regex,
    meta_name: Regex,
}

impl Patterns {
    pub fn new() -> Result<Self, regex::Error> {
        Ok(Self {
            frontmatter: frontmatter::Frontmatter::new()?,
            refs: refs::Refs::new()?,
            access: access::Access::new()?,
            prose: launch::prose_pattern()?,
            strip: Regex::new(r"\A---\r?\n(?s:.)*?\r?\n---(?:\r?\n)?")?,
            meta_name: Regex::new(&format!(r"name:{}*'([a-z][a-z0-9-]*)'", js::SPACE))?,
        })
    }
}

/// Each problem as its gate line, `FAIL  <where> :: <what>`.
#[derive(Default)]
pub struct Report {
    pub lines: Vec<String>,
}

impl Report {
    pub fn fail(&mut self, place: &str, msgs: impl IntoIterator<Item = String>) {
        self.lines
            .extend(msgs.into_iter().map(|m| format!("FAIL  {place} :: {m}")));
    }
}

/// The names in `dir` ending in `suffix`, the suffix cut when `cut`, sorted.
fn names(dir: &Path, suffix: &str, cut: bool) -> io::Result<Vec<String>> {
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
fn workflow_names(dir: &Path, meta_name: &Regex) -> io::Result<Vec<String>> {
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
fn plugin_name(root: &Path) -> String {
    let manifest = js::read(&root.join(MANIFEST)).ok();
    let value = manifest.and_then(|m| serde_json::from_str::<serde_json::Value>(&m).ok());
    let name = value
        .as_ref()
        .and_then(|v| v.get("name"))
        .and_then(|n| n.as_str());
    name.unwrap_or_default().to_owned()
}

pub fn run(
    root: &Path,
    args: &[String],
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> io::Result<u8> {
    if let Some(code) = no_arguments(NAME, args, err)? {
        return Ok(code);
    }
    let patterns = match Patterns::new() {
        Ok(p) => p,
        Err(e) => {
            writeln!(err, "{NAME}: {e}")?;
            return Ok(FAILED);
        }
    };
    let mut report = Report::default();
    let has_skill = |dir: &Path| -> io::Result<Vec<String>> {
        let all = names(dir, "", false)?;
        Ok(all
            .into_iter()
            .filter(|d| dir.join(d).join("SKILL.md").exists())
            .collect())
    };
    let skills = listed(root, SKILLS, has_skill, &mut report);
    let agents = listed(root, AGENTS, |d| names(d, ".md", true), &mut report);
    let workflows = listed(
        root,
        WORKFLOWS,
        |d| workflow_names(d, &patterns.meta_name),
        &mut report,
    );
    let launch = launch::Known {
        plugin: plugin_name(root),
        workflows: workflows.iter().cloned().collect(),
        agents: agents.iter().cloned().collect(),
    };
    if launch.plugin.is_empty() {
        report.fail(MANIFEST, ["no plugin name — launch names in bodies cannot be checked (this is a misconfiguration, not a pass)".to_owned()]);
    }
    let known: BTreeSet<String> = skills
        .iter()
        .chain(&agents)
        .chain(&workflows)
        .cloned()
        .collect();
    let scan = scan::Scan {
        root,
        patterns: &patterns,
        known: &known,
        launch: &launch,
        skills: &skills,
    };
    scan.all(&agents, &mut report);
    for line in &report.lines {
        writeln!(err, "{line}")?;
    }
    writeln!(
        out,
        "checked {} skills, {} agents, {} workflows",
        skills.len(),
        agents.len(),
        workflows.len()
    )?;
    if report.lines.is_empty() {
        writeln!(out, "\nall clean")?;
        return Ok(PASSED);
    }
    writeln!(out, "\n{} problem(s)", report.lines.len())?;
    Ok(FAILED)
}

#[cfg(test)]
mod tests;
