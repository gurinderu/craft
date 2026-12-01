//! Which files the OpenCode package carries: the review's content, OpenCode's agents and commands, the skills
//! OpenCode gets, the few files the binary needs to take the package as its plugin root, and every module the two
//! entries and the scripts a shipped Markdown file names reach through their relative imports.

use std::collections::{BTreeSet, VecDeque};
use std::fs;
use std::path::Path;

use super::{PLUGIN, SERVER, TUI, imports, scripts_named};

/// The skills install.sh leaves out too: develop drives craft's engines through Claude Code's Workflow tool,
/// codex-review `codex exec`. The audit is OpenCode's `audit` tool (realm @nick/craft, node #562 B9).
pub const SKIPPED_SKILLS: [&str; 2] = ["develop", "codex-review"];
/// Read whole at run time: the review's content, OpenCode's agents and commands, and the Claude Code agents whose
/// prompts the binary puts before a task (its `rubric_of` reads `<root>/integrations/claude-code/agents`).
const TREES: [&str; 4] = [
    "content",
    "integrations/opencode/agents",
    "integrations/opencode/commands",
    "integrations/claude-code/agents",
];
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

/// The npm packages `file` (relative to the package root) imports at run time that its host does not supply.
pub fn npm_imports_of(file: &str, text: &str) -> Result<Vec<String>, String> {
    let supplied = host_supplied(file);
    Ok(imports::value_imports_of(file, text)?
        .into_iter()
        .filter(|s| {
            !s.starts_with('.') && !s.starts_with("node:") && !supplied.contains(&s.as_str())
        })
        .collect())
}

/// `a/b` joined and normalized as `path.posix.normalize(path.posix.join(a, b))`.
fn normalize(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|p| *p != "..") => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    if parts.is_empty() {
        ".".to_owned()
    } else {
        parts.join("/")
    }
}

/// `spec` from the file `from` (both relative to `root`): the file itself, or, for a type-only import, the declaration
/// file a `.js` name stands for. Neither there is refused, so a module the package needs is never silently left out,
/// and so is a name that climbs out of `root`: the package keeps the checkout's layout, so it would land outside it.
fn resolve_in(root: &Path, from: &str, import: &imports::Import) -> Result<String, String> {
    let spec = &import.spec;
    let dir = from.rsplit_once('/').map_or(".", |(d, _)| d);
    let rel = normalize(&format!("{dir}/{spec}"));
    if rel.starts_with("../") {
        return Err(format!(
            "{from} imports {spec}, which resolves outside the checkout"
        ));
    }
    let declaration = rel
        .strip_suffix(".js")
        .filter(|_| !import.value)
        .map(|stem| format!("{stem}.d.ts"));
    for candidate in [Some(rel), declaration].into_iter().flatten() {
        let path = root.join(&candidate);
        match fs::metadata(&path) {
            Ok(metadata) if metadata.is_file() => return Ok(candidate),
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("{}: {e}", path.display())),
        }
    }
    Err(format!(
        "{from} imports {spec}, which is not in the checkout"
    ))
}

/// Every file the `entries` reach through relative imports, the entries included, relative to `root`, sorted. One
/// that imports an npm package at run time is refused: the package would not have it.
pub fn module_closure(root: &Path, entries: &[String]) -> Result<Vec<String>, String> {
    let mut seen: BTreeSet<String> = entries.iter().cloned().collect();
    let mut queue: VecDeque<String> = entries.iter().cloned().collect();
    while let Some(file) = queue.pop_front() {
        let text = crate::js::read(&root.join(&file)).map_err(|e| format!("{file}: {e}"))?;
        let npm = npm_imports_of(&file, &text)?;
        if !npm.is_empty() {
            return Err(format!(
                "{file} imports {} at run time; the package installs no dependencies",
                npm.join(", ")
            ));
        }
        for import in imports::imports_of(&file, &text)?
            .iter()
            .filter(|i| i.spec.starts_with('.'))
        {
            let next = resolve_in(root, &file, import)?;
            if seen.insert(next.clone()) {
                queue.push_back(next);
            }
        }
    }
    Ok(seen.into_iter().collect())
}

/// Every entry under `dir` that is not a directory (a symlink counts as one, as Node's recursive `readdir` lists
/// it), relative to `root`.
fn files_under(root: &Path, dir: &str, out: &mut Vec<String>) -> Result<(), String> {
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

/// Every file of each skill directory OpenCode gets: a real directory with a SKILL.md, not a skipped one.
fn skill_files(
    root: &Path,
    out: &mut Vec<String>,
    file_type: impl Fn(&fs::DirEntry) -> std::io::Result<fs::FileType>,
) -> Result<(), String> {
    let skills = root.join("skills");
    for entry in fs::read_dir(&skills).map_err(|e| format!("{}: {e}", skills.display()))? {
        let entry = entry.map_err(|e| format!("{}: {e}", skills.display()))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let kind = file_type(&entry).map_err(|e| format!("{}: {e}", entry.path().display()))?;
        if !kind.is_dir() || SKIPPED_SKILLS.contains(&name.as_str()) {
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
    Ok(())
}

/// Every file the package carries, relative to `root`, sorted.
pub fn package_files(root: &Path) -> Result<Vec<String>, String> {
    let mut content = Vec::new();
    for dir in TREES {
        files_under(root, dir, &mut content)?;
    }
    skill_files(root, &mut content, fs::DirEntry::file_type)?;
    let mut entries: Vec<String> = [SERVER, TUI]
        .iter()
        .map(|e| e.trim_start_matches("./").to_owned())
        .collect();
    // Keep the entry older skills named for one release, even though current Markdown no longer names it.
    entries.push("integrations/shared/engine-source-map.mjs".to_owned());
    entries.extend(scripts_named(root, &content)?);
    let mut all: BTreeSet<String> = module_closure(root, &entries)?.into_iter().collect();
    all.extend(content);
    all.extend(FILES.iter().map(|f| (*f).to_owned()));
    Ok(all.into_iter().collect())
}

#[cfg(test)]
mod tests;
