//! What craft's own OpenCode agents may read outside the repository, as `opencode debug agents`
//! (2.x) lists their `external_directory` rules: a task on such an agent whose prompt names craft's
//! skills under a root it may not read is refused the read (realm @nick/craft, node #953). The run
//! takes OpenCode's own package of this release as its root when the root is not otherwise known —
//! never a directory inside the repository under review, whose `.opencode/` config can write such a
//! rule — and a task of an own agent that still may not read the root runs on `review-task`.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};

use craft_review::prompts::{plugin_path, plugin_root_at};
use serde_json::Value;

use super::opencode::{OWN_AGENTS, RECALL_AGENT};

/// One `external_directory` rule of an agent, in the order OpenCode lists them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Rule {
    pub(crate) resource: String,
    pub(crate) allow: bool,
}

/// The rules of each of craft's agents whose rules OpenCode listed: the own agents' and the recall's.
pub(crate) type Reads = BTreeMap<String, Vec<Rule>>;

/// The package's `package.json` name, as `cargo xtask materialize-opencode` writes it.
const PACKAGE_NAME: &str = "craft-opencode";

/// The `external_directory` rules of each own agent and of the recall's in `debug agents`' list; an
/// agent listed with no `permissions` at all is left out, its reads unknown.
pub(crate) fn reads_of(list: &Value) -> Reads {
    let agents = list.as_array().map(Vec::as_slice).unwrap_or_default();
    agents
        .iter()
        .filter_map(|a| {
            let id = a.get("id").and_then(Value::as_str)?;
            let rules = a.get("permissions").and_then(Value::as_array)?;
            (OWN_AGENTS.contains(&id) || id == RECALL_AGENT)
                .then(|| (id.to_owned(), rules_of(rules)))
        })
        .collect()
}

fn rules_of(rules: &[Value]) -> Vec<Rule> {
    let s = |r: &Value, k: &str| r.get(k).and_then(Value::as_str).map(str::to_owned);
    rules
        .iter()
        .filter(|r| s(r, "action").as_deref() == Some("external_directory"))
        .filter_map(|r| {
            Some(Rule {
                resource: s(r, "resource")?,
                allow: s(r, "effect")? == "allow",
            })
        })
        .collect()
}

/// Whether `name` matches `pattern` as OpenCode reads a path against it: `*` any run of
/// characters, every other character itself.
fn wildcard(pattern: &str, name: &str) -> bool {
    let mut parts = pattern.split('*');
    let first = parts.next().unwrap_or_default();
    let Some(mut rest) = name.strip_prefix(first) else {
        return false;
    };
    let mut parts: Vec<&str> = parts.collect();
    let Some(last) = parts.pop() else {
        return rest.is_empty();
    };
    for part in parts {
        match rest.split_once(part) {
            Some((_, after)) => rest = after,
            None => return false,
        }
    }
    rest.ends_with(last)
}

/// Whether `rules` let `path` be read: the last rule matching it decides; with none, OpenCode asks,
/// which a run's task cannot answer.
fn may_read(rules: &[Rule], path: &str) -> bool {
    rules
        .iter()
        .rev()
        .find(|r| wildcard(&r.resource, path))
        .is_some_and(|r| r.allow)
}

/// A file under the skills of `root`, as a task's prompt names it.
fn a_skill(root: &Path) -> String {
    plugin_path(root, "skills")
        .join("review-rules")
        .join("SKILL.md")
        .display()
        .to_string()
}

/// The largest manifest read: a package's own are a few hundred bytes.
const MANIFEST_MAX: u64 = 64 * 1024;

/// The JSON of the regular file `path`, read up to [`MANIFEST_MAX`]; `None` for anything else, or
/// for a file the cut leaves no JSON of.
fn manifest(path: &Path) -> Option<Value> {
    if !std::fs::metadata(path).ok()?.is_file() {
        return None;
    }
    let mut text = String::new();
    std::fs::File::open(path)
        .ok()?
        .take(MANIFEST_MAX)
        .read_to_string(&mut text)
        .ok()?;
    serde_json::from_str(&text).ok()
}

/// The version a plugin root's manifest names.
fn version_of(root: &Path) -> Option<String> {
    let manifest = manifest(&root.join(".claude-plugin/plugin.json"))?;
    manifest.get("version")?.as_str().map(str::to_owned)
}

/// Whether `dir` is craft's OpenCode package: its `package.json` names it.
fn is_package(dir: &Path) -> bool {
    manifest(&dir.join("package.json"))
        .is_some_and(|p| p.get("name").and_then(Value::as_str) == Some(PACKAGE_NAME))
}

/// Whether `dir` lies outside the repository that holds `cwd` — the nearest directory at or above
/// it with a `.git` — both as they really are, links followed.
fn outside(dir: &Path, cwd: &Path) -> bool {
    let real = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    let cwd = real(cwd);
    let top = cwd
        .ancestors()
        .find(|a| a.join(".git").exists())
        .unwrap_or(&cwd);
    !real(dir).starts_with(top)
}

/// The plugin root of the package OpenCode lets craft's agents read the skills of: a
/// `<dir>/skills/**` one of them may read whose `<dir>` lies outside the repository the run starts
/// in (`cwd`) and is craft's OpenCode package of `version`. Outside first: nothing the repository
/// holds is read.
pub(crate) fn package_root(reads: &Reads, version: &str, cwd: &Path) -> Option<PathBuf> {
    reads
        .values()
        .flatten()
        .filter(|r| r.allow)
        .filter_map(|r| r.resource.strip_suffix("/skills/**"))
        .map(Path::new)
        .filter(|dir| {
            dir.is_absolute()
                && !dir.as_os_str().to_string_lossy().contains('*')
                && outside(dir, cwd)
                && is_package(dir)
        })
        .filter_map(plugin_root_at)
        .find(|root| version_of(root).as_deref() == Some(version))
}

/// The agents a run's tasks may be placed on under `root`: an own agent OpenCode lists that may
/// not read the skills there is left out, said in `log`, so its tasks run on `review-task`.
pub(crate) fn readable(
    agents: Option<Vec<String>>,
    reads: &Reads,
    root: &Path,
    log: &dyn Fn(&str),
) -> Option<Vec<String>> {
    let skill = a_skill(root);
    let blind: Vec<&String> = reads
        .iter()
        .filter(|(id, rules)| OWN_AGENTS.contains(&id.as_str()) && !may_read(rules, &skill))
        .map(|(id, _)| id)
        .collect();
    for id in &blind {
        log(&format!(
            "⚠️ OpenCode's `{id}` may not read craft's skills under {} (the plugin root this run uses): its tasks run on `review-task` with its prompt body",
            plugin_path(root, "skills").display()
        ));
    }
    agents.map(|list| list.into_iter().filter(|a| !blind.contains(&a)).collect())
}

#[cfg(test)]
#[path = "reads_tests.rs"]
mod tests;
