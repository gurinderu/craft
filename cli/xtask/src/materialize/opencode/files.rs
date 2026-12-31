//! Which files the OpenCode package carries: the review's content, OpenCode's agents and commands, the skills
//! OpenCode gets, the few files the binary needs to take the package as its plugin root, and every module the two
//! entries and the scripts a shipped Markdown file names reach through their relative imports. The review plugin's
//! package is the same less the skills only the developer plugin carries, and less the scripts only those name; the root
//! README.md and LICENSE it adds are laid beside these files by `opencode.rs`.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use super::super::split::carried;
use super::{PLUGIN, TUI, scripts_named};
#[cfg(test)]
use crate::js::imports;
use crate::js::imports::reach::{self, Edge, Follow, Target, is_relative};
use crate::plugins::{DEVELOPER, REVIEW};

/// The skills install.sh leaves out too: codex-review, codex-triage and codex-audit drive craft's runs through
/// `codex exec`. OpenCode's triage is its `triage-findings` tool, its audit its `audit` tool (realm @nick/craft,
/// nodes #562 B9, #851).
pub const SKIPPED_SKILLS: [&str; 3] = ["codex-review", "codex-triage", "codex-audit"];
/// OpenCode's own skills, each standing in for the checkout's skill of its name and laid at `skills/<name>/` in the
/// package, as install.sh links it: the entry skill `craft`, whose checkout copy is a switch between hosts and whose
/// OpenCode body lives here (realm @nick/craft, node #854).
pub const OWN_SKILLS: &str = "integrations/opencode/skills";
/// Read whole at run time: the review's content, OpenCode's agents and commands, and the Claude Code agents whose
/// prompts the binary puts before a task (its `rubric_of` reads `<root>/integrations/claude-code/agents`).
const TREES: [&str; 4] = [
    "content",
    "integrations/opencode/agents",
    "integrations/opencode/commands",
    "integrations/claude-code/agents",
];
/// Whether `rel`, relative to the checkout, is Markdown a host hands its model, so the scripts it names are scripts a
/// host runs: what the package reads whole (`TREES`) and every skill — the package's, OpenCode's own (`OWN_SKILLS`),
/// and those it skips, which Claude Code and Codex ship. The package's own Markdown is all of this kind; `check-js-scope` roots its walk here.
pub fn host_markdown(rel: &str) -> bool {
    rel.ends_with(".md")
        && TREES
            .iter()
            .chain(&["skills", OWN_SKILLS])
            .any(|t| rel.strip_prefix(t).is_some_and(|r| r.starts_with('/')))
}

/// The binary takes `CRAFT_ROOT` (craft-cli.sh sets it to the package root) as a plugin root only when a Claude Code
/// manifest is there or under integrations/claude-code (`plugin_root_at`), and reads the plugin version from it:
/// without it `review run` stops at "no craft plugin root is known".
const FILES: [&str; 6] = [
    "bin/craft",
    "integrations/shared/craft-cli.sh",
    "integrations/shared/craft-fetch.sh",
    "integrations/shared/craft-fetch-http.sh",
    "integrations/shared/craft-hook-repo.sh",
    "integrations/claude-code/.claude-plugin/plugin.json",
];

/// What the host hands a module in-process, so the package need not carry it: OpenCode's TUI plugin gets its
/// renderer (as integrations/shared/config/.dependency-cruiser.mjs states it), and the 1.x entry's module, which
/// index.ts loads only inside `server`, an entry 2.x never calls (1.x has its packages from install.sh).
fn host_supplied(file: &str) -> &'static [&'static str] {
    if Some(file) == TUI.strip_prefix("./") {
        &["@opentui/solid", "solid-js"]
    } else if file.strip_prefix(PLUGIN) == Some("/host-v1.ts") {
        &["@opencode-ai/plugin"]
    } else {
        &[]
    }
}

/// The npm packages among `specs` (imported by `file`, relative to the package root) that its host does not
/// supply. A type-position or comment `import()` counts too: only an `import type` statement is left out.
fn unsupplied<'s>(file: &str, specs: impl IntoIterator<Item = &'s str>) -> Vec<String> {
    let supplied = host_supplied(file);
    specs
        .into_iter()
        .filter(|s| !is_relative(s) && !s.starts_with("node:") && !supplied.contains(s))
        .map(str::to_owned)
        .collect()
}

/// The npm packages `file` (relative to the package root) imports at run time that its host does not supply.
#[cfg(test)]
fn npm_imports_of(file: &str, text: &str) -> Result<Vec<String>, String> {
    let specs = imports::specs_of(file, text)?;
    Ok(unsupplied(file, specs.iter().map(String::as_str)))
}

/// Whether `rel` is a file under `root`. A directory is not; a path that cannot be inspected is refused.
fn is_file_in(root: &Path, rel: &str) -> Result<bool, String> {
    let path = root.join(rel);
    match fs::metadata(&path) {
        Ok(metadata) => Ok(metadata.is_file()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

/// Every file the `entries` reach through relative imports, type references included (the declaration files a
/// checker resolves), the entries included, relative to `root`, sorted. One that imports an npm package at run
/// time is refused: the package would not have it.
pub fn module_closure(root: &Path, entries: &[String]) -> Result<Vec<String>, String> {
    let reached = reach::reach(
        root,
        entries.iter().cloned(),
        Follow::LoadsAndTypes,
        &mut |rel| is_file_in(root, rel),
        &mut |file, edges: &[Edge]| {
            let npm = unsupplied(
                file,
                edges
                    .iter()
                    .filter(|(_, t)| *t == Target::Package)
                    .map(|(i, _)| i.spec.as_str()),
            );
            if npm.is_empty() {
                Ok(())
            } else {
                Err(format!(
                    "{file} imports {} at run time; the package installs no dependencies",
                    npm.join(", ")
                ))
            }
        },
    )?;
    Ok(reached.into_iter().collect())
}

/// Every entry under `dir` that is not a directory (a symlink counts as one, as Node's recursive `readdir` lists
/// it), relative to `root`.
pub fn files_under(root: &Path, dir: &str, out: &mut Vec<String>) -> Result<(), String> {
    let at = root.join(dir);
    for entry in fs::read_dir(&at).map_err(|e| format!("{}: {e}", at.display()))? {
        let entry = entry.map_err(|e| format!("{}: {e}", at.display()))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let rel = format!("{dir}/{name}");
        let kind = entry.file_type().map_err(|e| format!("{rel}: {e}"))?;
        if kind.is_dir() {
            files_under(root, &rel, out)?;
        } else {
            out.push(rel);
        }
    }
    Ok(())
}

/// The names of OpenCode's own skills: each directory under `OWN_SKILLS` with a SKILL.md; none when there is none.
pub fn own_skills(root: &Path) -> Result<BTreeSet<String>, String> {
    let dir = root.join(OWN_SKILLS);
    let entries = match fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(BTreeSet::new()),
        Err(e) => return Err(format!("{}: {e}", dir.display())),
    };
    let mut names = BTreeSet::new();
    for entry in entries {
        let entry = entry.map_err(|e| format!("{}: {e}", dir.display()))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let marker = dir.join(&name).join("SKILL.md");
        if marker
            .try_exists()
            .map_err(|e| format!("{}: {e}", marker.display()))?
        {
            names.insert(name);
        }
    }
    Ok(names)
}

/// The checkout file the package's `file` is copied from: a file of one of the `own` skills from `OWN_SKILLS`, any
/// other from the same path.
pub fn source_of(own: &BTreeSet<String>, file: &str) -> String {
    file.strip_prefix("skills/")
        .and_then(|rest| rest.split_once('/'))
        .filter(|(name, _)| own.contains(*name))
        .map_or_else(
            || file.to_owned(),
            |(name, rest)| format!("{OWN_SKILLS}/{name}/{rest}"),
        )
}

/// Every file of each skill directory OpenCode gets: a real directory with a SKILL.md, not a skipped one, and each
/// own skill's files in place of the checkout's skill of its name.
fn skill_files(
    root: &Path,
    out: &mut Vec<String>,
    file_type: impl Fn(&fs::DirEntry) -> std::io::Result<fs::FileType>,
) -> Result<(), String> {
    let own = own_skills(root)?;
    let skills = root.join("skills");
    for entry in fs::read_dir(&skills).map_err(|e| format!("{}: {e}", skills.display()))? {
        let entry = entry.map_err(|e| format!("{}: {e}", skills.display()))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let kind = file_type(&entry).map_err(|e| format!("{}: {e}", entry.path().display()))?;
        if !kind.is_dir() || SKIPPED_SKILLS.contains(&name.as_str()) || own.contains(&name) {
            continue;
        }
        // A marker that cannot be inspected is not a missing one: passing over it would drop a whole skill unsaid.
        let marker = skills.join(&name).join("SKILL.md");
        if marker
            .try_exists()
            .map_err(|e| format!("{}: {e}", marker.display()))?
        {
            files_under(root, &format!("skills/{name}"), out)?;
        }
    }
    for name in own {
        let mut files = Vec::new();
        files_under(root, &format!("{OWN_SKILLS}/{name}"), &mut files)?;
        out.extend(files.into_iter().filter_map(|f| {
            f.strip_prefix(OWN_SKILLS)
                .map(|rest| format!("skills{rest}"))
        }));
    }
    Ok(())
}

/// The `integrations/shared/*.mjs` scripts the package's Markdown `content` names, each file read where it is copied
/// from: an own skill's text, not the checkout's skill it stands in for.
fn scripts_of(root: &Path, content: &[String]) -> Result<Vec<String>, String> {
    let own = own_skills(root)?;
    let sources: Vec<String> = content.iter().map(|f| source_of(&own, f)).collect();
    scripts_named(root, &sources)
}

/// Every file the package carries, relative to `root`, sorted.
pub fn package_files(root: &Path) -> Result<Vec<String>, String> {
    files_without(root, &[])
}

/// The review plugin's package files, beside which `opencode.rs` lays the root README.md and LICENSE: the package's,
/// less the skills only the developer plugin carries.
pub fn review_files(root: &Path) -> Result<Vec<String>, String> {
    let (review, mut left_out) = (carried(root, REVIEW)?, carried(root, DEVELOPER)?);
    left_out.retain(|skill| !review.contains(skill));
    files_without(root, &left_out)
}

/// The skill whose directory holds the package's `file`.
fn skill_of(file: &str) -> Option<&str> {
    let (skill, _) = file.strip_prefix("skills/")?.split_once('/')?;
    Some(skill)
}

/// The package's files without the skills `left_out`, and so without the scripts no other Markdown names.
fn files_without(root: &Path, left_out: &[String]) -> Result<Vec<String>, String> {
    let mut content = Vec::new();
    for dir in TREES {
        files_under(root, dir, &mut content)?;
    }
    skill_files(root, &mut content, fs::DirEntry::file_type)?;
    content.retain(|f| skill_of(f).is_none_or(|skill| !left_out.iter().any(|s| s == skill)));
    let mut entries: Vec<String> = super::entries().map(str::to_owned).to_vec();
    entries.extend(scripts_of(root, &content)?);
    let mut all: BTreeSet<String> = module_closure(root, &entries)?.into_iter().collect();
    all.extend(content);
    all.extend(FILES.iter().map(|f| (*f).to_owned()));
    Ok(all.into_iter().collect())
}

#[cfg(test)]
mod tests;
