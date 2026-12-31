//! `cargo xtask check-skills`: the collection's authored config holds together. Every skill and agent has a valid
//! frontmatter whose `name` is its directory's or file's; every reference in a skill, an agent, an authored engine, a
//! prompt template, one of the other hosts' texts `deliveries::named` lists, one of the docs and data `docs` lists, a
//! string or the help text of the binary or a shipped script under one of craft's prefixes (`craft:<slug>`;
//! `craft-review:` and `craft-developer:`, `crate::plugins`) is written under a plugin the manifest ships and resolves to a skill, agent or workflow, under a new
//! prefix to one that plugin carries (`carriers`, #924); a prefix with no literal name after it (`craft:{engine}`) in the
//! same texts is held to a plugin the manifest ships alone, what it names being unknown, and so is a plugin before
//! craft's marketplace in an install command (`craft@craft`); what `exceptions` lists stays; a
//! scan that read no reference (an exception, a prefix with no literal name and an install command are none), launch name or argument
//! at all is a problem (`seen`); no body or manifest names a plugin craft must stay decoupled from; every relative `.md` link in a skill resolves; each host's body of the entry skill opens with its switch's
//! frontmatter (#854); a body names this plugin's workflows and agents to launch under the
//! plugin prefix (realm @nick/craft, node #83); an agent without the Skill tool reaches each skill it names by its
//! file (#599); the arguments a body names for an engine launch, in the forms `args` reads, are ones the binary takes (#945); each
//! skill carries one delivery mark and every skill the review loads by name is in the review's delivery (#924). Catches what the unit tests cannot: a renamed skill leaving a dangling pointer, or a new skill shipped
//! with a malformed or empty description.

use std::io::{self, Write};
use std::path::Path;

use regex::Regex;

use crate::checks::no_arguments;
use crate::cli::{FAILED, PASSED};
use crate::js;
use crate::plugins::{REVIEW, WHOLE};

mod access;
mod args;
mod carriers;
pub mod deliveries;
mod docs;
mod entry;
mod exceptions;
mod frontmatter;
pub mod inventory;
pub mod launch;
mod manifests;
mod refs;
mod scan;
mod seen;

pub const NAME: &str = "check-skills";

pub const SKILLS: &str = "skills";
pub const AGENTS: &str = "integrations/claude-code/agents";
pub const WORKFLOWS: &str = "integrations/claude-code/workflows";
pub const MANIFEST: &str = "integrations/claude-code/.claude-plugin/plugin.json";
pub use docs::DEVELOPER_README;
pub use manifests::CODEX as CODEX_MANIFEST;

/// The patterns the scan reads with, compiled once.
pub struct Patterns {
    pub frontmatter: frontmatter::Frontmatter,
    pub refs: refs::Refs,
    pub routes: entry::routes::Routes,
    pub access: access::Access,
    pub args: args::Args,
    pub prose: Regex,
    pub strip: Regex,
    pub meta_name: Regex,
}

impl Patterns {
    pub fn new() -> Result<Self, regex::Error> {
        Ok(Self {
            frontmatter: frontmatter::Frontmatter::new()?,
            refs: refs::Refs::new()?,
            routes: entry::routes::Routes::new()?,
            access: access::Access::new()?,
            args: args::Args::new()?,
            prose: launch::prose_pattern()?,
            strip: Regex::new(r"\A---\r?\n(?s:.)*?\r?\n---(?:\r?\n)?")?,
            meta_name: Regex::new(&format!(r"name:{}*'([a-z][a-z0-9-]*)'", js::SPACE))?,
        })
    }
}

/// Each problem as its gate line, `FAIL  <where> :: <what>`, once: a name may stand in many strings of one file.
#[derive(Default)]
pub struct Report {
    pub lines: Vec<String>,
    pub seen: seen::Seen,
    pub excused: Vec<&'static exceptions::Exception>,
}

impl Report {
    pub fn fail(&mut self, place: &str, msgs: impl IntoIterator<Item = String>) {
        for m in msgs {
            let line = format!("FAIL  {place} :: {m}");
            if !self.lines.contains(&line) {
                self.lines.push(line);
            }
        }
    }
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
    let (skills, agents, workflows) = inventory::read(root, &patterns.meta_name, &mut report);
    let launch = launch::Known {
        plugin: inventory::plugin_name(root),
        workflows: workflows.iter().cloned().collect(),
        agents: agents.iter().cloned().collect(),
    };
    if launch.plugin.is_empty() {
        report.fail(MANIFEST, ["no plugin name — launch names in bodies cannot be checked (this is a misconfiguration, not a pass)".to_owned()]);
    } else if ![WHOLE, REVIEW].contains(&launch.plugin.as_str()) {
        report.fail(
            MANIFEST,
            [format!(
                "names the plugin `{}`, not one that carries the workflows and agents: `{WHOLE}` or `{REVIEW}`",
                launch.plugin
            )],
        );
    }
    let marks = deliveries::marks(root);
    let carriers = carriers::Carriers {
        launch: &launch,
        skills: &skills,
        marks: &marks,
    };
    let scan = scan::Scan {
        root,
        patterns: &patterns,
        carriers: &carriers,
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
