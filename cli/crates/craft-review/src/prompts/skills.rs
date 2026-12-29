//! The skills a task's prompt tells its agent to load (its rubric, a lens brief's skill, the
//! exclusion file of the rubric), each named by the absolute path of its file in the plugin. Any
//! agent with a file-reading tool can then reach the rubric, whatever host runs it and whether or
//! not it has a Skill tool. A prompt names a whole skill ("the rust-review skill") or one rubric file
//! of a skill ("the rust-review/unsafe.md rubric"), told apart by the `/` in the name. A name no
//! path can be found for is said in the prompt, and the report names the run as degraded
//! ([`unresolved`]). A run an earlier craft started names a Rust topic as a skill of its own ("the
//! rust-<topic> skill"): a plugin without that skill gives the topic's rubric file for it.

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;

use super::{PromptContext, holds_skills, plugin_candidates, plugin_path, skills_dir};
use crate::state::Task;

/// A skill named in prose ("the rust-review skill", "Load the sql-review skill"), or one rubric file
/// of a skill ("the rust-review/unsafe.md rubric").
static NAMED: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\bthe (?:([a-z][a-z0-9-]*) skill|([a-z][a-z0-9-]*/[a-z][a-z0-9-]*\.md) rubric)\b",
    )
    .ok()
});

/// Where `name`, a skill or a rubric file of one as [`mentioned`] gives it, lies under the plugin
/// root.
#[must_use]
pub fn rel(name: &str) -> String {
    if name.contains('/') {
        format!("skills/{name}")
    } else {
        format!("skills/{name}/SKILL.md")
    }
}

/// The skills craft's own content names: in a prompt template's prose, or as a profile's rubric,
/// navigation skill or a lens catalogue's skill. One a task names that the plugin root lacks is a
/// rubric the task cannot read, said as missing; any other word ("the owning skill") is prose.
static KNOWN: LazyLock<Vec<String>> =
    LazyLock::new(|| known(&crate::profile::Profile::all().unwrap_or_default()));

/// [`KNOWN`] over `profiles`, sorted, each once.
fn known(profiles: &[crate::profile::Profile]) -> Vec<String> {
    let mut out: Vec<String> = crate::content::prompt_texts().flat_map(mentioned).collect();
    for p in profiles {
        out.push(p.rubric_skill.clone());
        out.push(p.nav_skill.clone());
        // The roster and the floor alike: a floor lens is dispatched as a roster lens is.
        for l in p.lenses.iter().chain(&p.floor_lenses) {
            out.push(p.rubric_of(&l.id).to_owned());
            out.extend(l.catalogue.as_ref().and_then(|c| catalogue_skill(&c.file)));
        }
    }
    out.retain(|n| !n.is_empty());
    out.sort();
    out.dedup();
    out
}

/// The skill a catalogue file lies in: `compatibility` for `skills/compatibility/catalogue.md`.
fn catalogue_skill(file: &str) -> Option<String> {
    let (skill, _) = file.strip_prefix("skills/")?.split_once('/')?;
    Some(skill.to_owned())
}

/// Every skill the review loads by name from its own content — a prompt template this crate
/// carries naming "the X skill" or, given as `X/<file>.md`, a rubric file of one, a profile's rubric and navigation skill, a lens's own rubric and
/// catalogue, the roster's and the floor's — the one list the review's prompts resolve names
/// against, for the gate that holds each in the review's delivery. The audit's and the triage's
/// templates, which their own crates carry, are not in it.
///
/// # Errors
/// When a profile does not load.
pub fn named_skills() -> Result<Vec<String>, crate::content::ContentError> {
    Ok(known(&crate::profile::Profile::all()?))
}

/// The skill names `text` mentions, without stripping any blocks, each once, in appearance order.
fn mentioned_raw(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let Some(re) = NAMED.as_ref() else {
        return out;
    };
    for c in re.captures_iter(text) {
        let Some(name) = c.get(1).or_else(|| c.get(2)) else {
            continue;
        };
        let name = name.as_str().to_ascii_lowercase();
        if !out.contains(&name) {
            out.push(name);
        }
    }
    out
}

/// Lines that begin a terminal untrusted block (nothing with trusted skill names follows).
const TERMINAL_UNTRUSTED: [&str; 6] = [
    "PROJECT MEMORY:",
    "FINDING: [",
    "BATCH (",
    "FINDINGS:",
    "QUOTED DATA:",
    "SKILL FILES:",
];

/// Finds the line index where trusted lens instructions (`ASSIGNED LENS:` or, in synthetic
/// prompts without one, `SLICE:`) resume after a `CHANGE CONTEXT:` line at `cc`.
/// Uses the LAST `ASSIGNED LENS:` (or last `SLICE:` before any finding block) so spoofed lines
/// inside `STATED SPEC` cannot end `CHANGE CONTEXT:` early.
fn resume_after_change_context(lines: &[&str], cc: usize) -> Option<usize> {
    let tail = lines.get(cc + 1..)?;
    if let Some(rel) = tail.iter().rposition(|l| l.starts_with("ASSIGNED LENS:")) {
        return Some(cc + 1 + rel);
    }
    let before_finding = tail
        .iter()
        .position(|l| l.starts_with("FINDING: [") || l.starts_with("BATCH ("))
        .unwrap_or(tail.len());
    tail.get(..before_finding)?
        .iter()
        .rposition(|l| l.starts_with("SLICE:"))
        .map(|rel| cc + 1 + rel)
}

fn skip_until(lines: &[&str], start: usize, stop_at: &[&str]) -> usize {
    lines
        .get(start..)
        .and_then(|rest| {
            rest.iter()
                .position(|l| stop_at.iter().any(|s| l.starts_with(s)))
        })
        .map_or(lines.len(), |rel| start + rel)
}

fn skip_stated_spec(lines: &[&str], i: usize) -> usize {
    if lines.get(i + 1).copied() == Some("\"\"\"") {
        return lines
            .get(i + 2..)
            .and_then(|rest| rest.iter().position(|l| *l == "\"\"\""))
            .map_or(lines.len(), |rel| i + 3 + rel);
    }
    skip_until(lines, i + 1, &["ASSIGNED LENS:", "SLICE:"])
}

/// If `lines[i]` begins a bounded untrusted data block (outside `CHANGE CONTEXT:`), returns the
/// index of the first line after it.
fn skip_untrusted_block(lines: &[&str], i: usize) -> Option<usize> {
    let line = *lines.get(i)?;
    if line.starts_with("STATED SPEC") {
        return Some(skip_stated_spec(lines, i));
    }
    if line.starts_with("CONSUMERS:") || line.starts_with("ALREADY-FOUND") {
        return Some(skip_until(
            lines,
            i + 1,
            &["ASSIGNED LENS:", "SLICE:", "Return "],
        ));
    }
    if line.starts_with("DESIGN SEED:") {
        return Some(skip_until(
            lines,
            i + 1,
            &["PROSE FILES:", "MUTANTS:", "PROJECT MEMORY:"],
        ));
    }
    if line.starts_with("   The consumers list (") || line.starts_with("The consumers list (") {
        return Some(skip_until(lines, i + 1, &["2. Wire files"]));
    }
    if line.starts_with("3. Questions the lenses left open") {
        return Some(skip_until(lines, i + 1, &["For each finding"]));
    }
    if line.starts_with("Finding (") {
        return Some(skip_until(lines, i + 1, &["Read the cited code"]));
    }
    if line.starts_with("SCOPE:")
        || line.starts_with("PROSE FILES:")
        || line.starts_with("INTENT (what the change should do):")
        || line.starts_with("HOT FILES (scrutinize harder):")
    {
        return Some(i + 1);
    }
    None
}

/// Removes untrusted repository, consumer, memory and finding data blocks from `text` before
/// scanning for `the <name> skill`, while keeping trusted template headers and `ASSIGNED LENS:` /
/// `SLICE:` instructions.
fn strip_untrusted_data(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::with_capacity(lines.len());
    let mut i = 0;
    while let Some(&line) = lines.get(i) {
        if line.starts_with("CHANGE CONTEXT:") {
            match resume_after_change_context(&lines, i) {
                Some(next) => {
                    i = next;
                    continue;
                }
                None => break,
            }
        }
        if TERMINAL_UNTRUSTED.iter().any(|h| line.starts_with(h)) {
            break;
        }
        if let Some(next) = skip_untrusted_block(&lines, i) {
            i = next;
            continue;
        }
        out.push(line);
        i += 1;
    }
    out.join("\n")
}

/// The skill names `prompt` mentions outside trusted-prefix inlined rubric blocks and untrusted
/// repository/finding data blocks, each once, in appearance order.
#[must_use]
pub fn mentioned(prompt: &str) -> Vec<String> {
    let visible = crate::rubric_inline::strip_inlined_blocks(prompt);
    let trusted = strip_untrusted_data(&visible);
    mentioned_raw(&trusted)
}

/// Whether `prompt` needs external skill files from disk (false when craft inlined its rubrics in
/// the trusted prefix and no `SKILL FILES:` block or plugin skills path remains).
#[must_use]
pub fn needs_external_skills(prompt: &str, skills_dir: Option<&Path>) -> bool {
    if crate::rubric_inline::inlined_skills(prompt).is_empty() {
        return true;
    }
    prompt.contains("SKILL FILES:")
        || prompt.contains("${CLAUDE_PLUGIN_ROOT}/skills/")
        || skills_dir.is_some_and(|dir| prompt.contains(&dir.display().to_string()))
}

/// A skill or rubric file a prompt names, with its file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// The name the prompt gives it.
    pub said: String,
    /// The name its file goes by ([`rel`]): `said`, but for a topic found in the rubric
    /// ([`topic_file`]).
    pub name: String,
    pub file: PathBuf,
}

/// The skills and rubric files `prompt` names whose file the run found, so its SKILL FILES block
/// points the agent at each; one named without a file is the report's [`unresolved`] note instead.
#[must_use]
pub fn found(ctx: &PromptContext, prompt: &str) -> Vec<Found> {
    resolve(ctx, prompt).0
}

/// The plugin root the run knows, `None` when it knows none.
fn root(ctx: &PromptContext) -> Option<&Path> {
    ctx.craft_root
        .as_deref()
        .filter(|r| !r.is_empty())
        .map(Path::new)
}

/// The file of `name`, a skill or a rubric file of one, under the plugin `root`, when it is there.
fn file(root: &Path, name: &str) -> Option<PathBuf> {
    Some(plugin_path(root, &rel(name))).filter(|p| p.is_file())
}

/// The rubric file a Rust topic's skill would be named as: `rust-review/unsafe.md` for `rust-unsafe`.
fn topic_of(name: &str) -> Option<String> {
    let topic = name.strip_prefix("rust-")?;
    Some(format!("{RUST_RUBRIC}/{topic}.md"))
}

/// The skill whose directory holds the Rust topics' rubric files.
const RUST_RUBRIC: &str = "rust-review";

/// The rubric file under `root` of the topic `said`, which an earlier craft's prompt names as a
/// skill of its own. A file the rubric itself links (`rules.md`) is a part of it, no topic.
fn topic_file(root: &Path, said: &str) -> Option<Found> {
    let name = topic_of(said)?;
    let file = file(root, &name)?;
    let link = format!("]({}", file.file_name()?.to_str()?);
    let rubric = std::fs::read_to_string(plugin_path(root, &rel(RUST_RUBRIC))).unwrap_or_default();
    (!rubric.contains(&link)).then(|| Found {
        said: said.to_owned(),
        name,
        file,
    })
}

/// What `prompt` names as skills: each found with its file, and the names left without one. With
/// a root, a word that names neither a skill of the plugin nor one craft's own content names
/// ("the owning skill") is no skill; without one, every name is left without a file.
fn resolve(ctx: &PromptContext, prompt: &str) -> (Vec<Found>, Vec<String>) {
    resolve_known(ctx, prompt, &KNOWN)
}

/// [`resolve`], a name the root lacks kept as missing only when the plugin has its directory or
/// `known` holds it, or holds the rubric file of the topic it names. When `ctx.installed_only` is
/// set (`craft-audit`, realm @nick/craft, #714), nothing is stripped or excluded as inlined, so
/// text agents and the repository wrote is read too, and no name there is taken for a topic's.
fn resolve_known(ctx: &PromptContext, prompt: &str, known: &[String]) -> (Vec<Found>, Vec<String>) {
    let names: Vec<String> = if ctx.installed_only {
        mentioned_raw(prompt)
    } else {
        let inlined = crate::rubric_inline::inlined_skills(prompt);
        mentioned(prompt)
            .into_iter()
            .filter(|name| !inlined.iter().any(|s| s == name))
            .collect()
    };
    // A root that holds none of the review's skills is as good as none: every name is left without a file.
    let Some(root) = root(ctx).filter(|r| holds_skills(r)) else {
        return (Vec::new(), names);
    };
    let skills = skills_dir(root);
    let mut found = Vec::new();
    let mut missing = Vec::new();
    let is_known =
        |name: &String| known.contains(name) || topic_of(name).is_some_and(|t| known.contains(&t));
    for name in names {
        if let Some(file) = file(root, &name) {
            found.push(Found {
                said: name.clone(),
                name,
                file,
            });
        } else if let Some(topic) = topic_file(root, &name).filter(|_| !ctx.installed_only) {
            found.push(topic);
        } else if skills.join(&name).exists() || is_known(&name) {
            missing.push(name);
        }
    }
    (found, missing)
}

/// The skills `prompt` names that the plugin holds, with their file or without one: a word that
/// names no skill of the plugin ("the owning skill") is left out. Unlike [`block`], a skill craft's
/// content names but the plugin lacks is left out too: the audit asks this of text agents and tools
/// wrote, and requires the skills its own template names apart.
#[must_use]
pub fn named(ctx: &PromptContext, prompt: &str) -> Vec<String> {
    let (found, missing) = resolve_known(ctx, prompt, &[]);
    found.into_iter().map(|f| f.name).chain(missing).collect()
}

/// What a lens told to read its rubric skills whole is told of their sections written for a whole
/// review session — the project's gate, CI, posting, verifying, the verdict, dispatching agents —,
/// which the engine does itself (`content/prompts/lens-rubric-scope.md`). Only a lens is told: a
/// verifier re-runs a tool on its cited file, and an audit dimension runs the tools its prompt names.
///
/// # Errors
/// When the content file is missing.
pub fn lens_scope() -> Result<String, crate::content::ContentError> {
    crate::content::text("lens-rubric-scope").map(|t| format!("\n\n{t}"))
}

/// The block a task's prompt ends with: where each skill it names is, "" when it names none.
#[must_use]
pub fn block(ctx: &PromptContext, prompt: &str) -> String {
    let (found, missing) = resolve(ctx, prompt);
    if found.is_empty() && missing.is_empty() {
        return String::new();
    }
    let mut out = String::from(
        "\n\nSKILL FILES: REQUIRED — these skills are NOT inlined above and override any empty-`rubricRead` default. Before judging, you MUST read each listed file WHOLE with the Read tool (no Skill tool is needed; never `head`, `sed -n`, or a partial range), and when your answer schema has `rubricRead`, you MUST list the absolute path of every listed file you read in `rubricRead` (never omit `rubricRead` or leave it `[]`):",
    );
    for Found { said, name, file } in &found {
        out.push_str(&format!("\n- `{said}`: `{}`", file.display()));
        // A rubric file is whole by itself; a skill's `SKILL.md` leads to the files beside it.
        if !name.contains('/') {
            out.push_str(&format!(
                " (the files it names, such as rules.md or fp-rules.md, are in `{}/`)",
                file.parent().unwrap_or(file).display()
            ));
        }
    }
    for name in &missing {
        out.push_str(&format!(
            "\n- `{name}`: no absolute path is known to this run (craft's plugin root is unknown or holds no such skill). Try {} and expand the variables with Bash. If none is readable, say so in your answer: the report names this run as degraded.",
            plugin_candidates(ctx, &rel(name))
        ));
    }
    out
}

/// The skills the run's tasks named that no absolute path was found for, each once: the report's
/// degraded note, so a task that judged without its rubric is never read as a clean one.
#[must_use]
pub fn unresolved(ctx: &PromptContext, tasks: &[Task]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for t in tasks {
        for name in resolve(ctx, &t.prompt).1 {
            if !out.contains(&name) {
                out.push(name);
            }
        }
    }
    out
}

/// Keeps in `run` the skills its current tasks named that no path was found for, beside those
/// earlier steps' tasks named: the report names each once, whatever phase the run ends in.
pub fn keep_unresolved(run: &mut crate::state::RunState) {
    for name in unresolved(&run.context, &run.tasks) {
        if !run.skills_unresolved.contains(&name) {
            run.skills_unresolved.push(name);
        }
    }
}

#[cfg(test)]
#[path = "skills_tests.rs"]
mod tests;
