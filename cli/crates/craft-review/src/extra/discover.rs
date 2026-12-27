//! Discovery of the session project's reviewing roles, as `chosenExtraLenses` and
//! `pickRepoReviewers` in the engine choose them (realm @nick/craft, nodes #295, #414): the agent
//! definitions directly under `.claude/agents` at the top of the project the session runs in — read
//! by the binary itself, where the engine asks an agent to list them — kept when their description
//! says they review or audit, names no editing duty, they are not craft's own, and they hold no
//! edit tool, nor does another file of their name (realm @nick/craft, node #844). Only on that
//! project: a reviewed repository of another git common dir runs none.

use craft_step::claude::plugin::unprefixed;
use craft_store::js::JsStr;
use std::path::{Path, PathBuf};

use super::agent_type_form;
use super::files_read::{AgentFiles, read_agent_files};
use super::frontmatter::Definition;
use crate::git;

/// What discovery says when the reviewed repository is not the session's project.
pub const DISCOVERY_SKIPPED: &str = "discovery skipped: repo is not this session's project";

const REVIEW_WORDS: &[&str] = &[
    "review",
    "reviews",
    "reviewer",
    "reviewing",
    "audit",
    "audits",
    "auditor",
    "critic",
    "critique",
    "critiques",
];
const EDIT_VERBS: &[&str] = &[
    "edit",
    "edits",
    "implement",
    "implements",
    "refactor",
    "refactors",
    "apply",
    "applies",
    "write",
    "writes",
    "fix",
    "fixes",
];
const EDIT_OBJECTS: &[&str] = &[
    "code", "file", "files", "change", "changes", "fix", "fixes", "patch", "patches",
];
const EDIT_TOOLS: &[&str] = &["Edit", "Write", "MultiEdit", "NotebookEdit"];

/// The agent definitions the session's project declares directly under `.claude/agents`, for a
/// review of `repo`; none read when `repo` is not that project.
pub(crate) fn declared(session: &Path, repo: &Path) -> Option<Vec<Definition>> {
    declared_files(session, repo).map(|f| f.defs)
}

/// The agent files the session's project declares directly under `.claude/agents`, those it could
/// not read named, for a review of `repo`; none read when `repo` is not that project.
pub(crate) fn declared_files(session: &Path, repo: &Path) -> Option<AgentFiles> {
    if !applies(session, repo) {
        return None;
    }
    let root = git::toplevel(session).unwrap_or_else(|_| session.to_path_buf());
    Some(read_agent_files(&root.join(".claude").join("agents")))
}

/// What discovery chose among the session project's agents.
#[derive(Debug, Default)]
pub(crate) struct Chosen {
    /// The reviewing agents it picked.
    pub agents: Vec<String>,
    /// What it read, said when it picked none.
    pub read: String,
    /// Those it would have picked but for another agent file of their name that can edit.
    pub editing: Vec<String>,
}

/// The reviewing agents discovery chooses among `declared`, and what it read when it chose none.
pub(crate) fn chosen(declared: Option<&[Definition]>) -> Chosen {
    let Some(defs) = declared else {
        return Chosen {
            read: DISCOVERY_SKIPPED.into(),
            ..Chosen::default()
        };
    };
    let (agents, editing) = reviewers(defs);
    let read = if defs.is_empty() {
        "the session's project declares no agent under .claude/agents".to_owned()
    } else {
        format!(
            "{} agent definition(s) read, none describes itself as reviewing without editing",
            defs.len()
        )
    };
    Chosen {
        agents,
        read,
        editing,
    }
}

/// Whether `repo` is the session's project: the same directory, or one git common dir.
fn applies(session: &Path, repo: &Path) -> bool {
    let canon = |p: &Path| p.canonicalize().ok();
    if canon(session).is_some() && canon(session) == canon(repo) {
        return true;
    }
    let common = |p: &Path| git::common_dir(p).ok().map(PathBuf::from);
    match (common(session), common(repo)) {
        (Some(a), Some(b)) => canon(&a).is_some() && canon(&a) == canon(&b),
        _ => false,
    }
}

/// The agents among `defs` that review and do not edit, each once: none of whose name another
/// file can edit ([`name_edits`]).
#[must_use]
pub fn pick_reviewers(defs: &[Definition]) -> Vec<String> {
    reviewers(defs).0
}

/// The agents among `defs` whose file reviews and does not edit, each once: those no file of that
/// name can edit, then those one can.
fn reviewers(defs: &[Definition]) -> (Vec<String>, Vec<String>) {
    let (mut picked, mut editing) = (Vec::new(), Vec::new());
    for d in defs.iter().filter(|d| reviews(d)) {
        let out = if name_edits(defs, &d.name) {
            &mut editing
        } else {
            &mut picked
        };
        if !out.contains(&d.name) {
            out.push(d.name.clone());
        }
    }
    (picked, editing)
}

/// Whether the file `d` describes a reviewer that does not edit and holds no edit tool.
fn reviews(d: &Definition) -> bool {
    let duty = unnegated(&d.description);
    agent_type_form(&d.name)
        && unprefixed(&d.name.to_lowercase()).is_none()
        && has_word(&duty, REVIEW_WORDS)
        && !edits(&duty)
        && !may_edit(&d.tools, &d.disallowed)
}

/// Whether an agent file among `defs` that names `name` can edit: which of two files of one name
/// the host runs is not known, so one is enough to keep the name from running as a reviewer
/// (realm @nick/craft, node #844).
pub(crate) fn name_edits(defs: &[Definition], name: &str) -> bool {
    defs.iter()
        .any(|d| d.name == name && may_edit(&d.tools, &d.disallowed))
}

/// The words of `s`, lower-cased, as `\b` bounds them: runs of letters, digits and `_`.
fn words(s: &str) -> Vec<String> {
    s.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

fn has_word(s: &str, set: &[&str]) -> bool {
    words(s).iter().any(|w| set.contains(&w.as_str()))
}

/// `s` with each clause that says what the agent is NOT for (`not for|to|a|an …`, to the next
/// period) taken out: it names no duty.
fn unnegated(s: &str) -> String {
    s.split_inclusive('.')
        .map(|sentence| {
            let lower = sentence.to_ascii_lowercase();
            let cut = lower
                .match_indices("not")
                .find(|&(at, _)| negates(&lower, at));
            match cut.and_then(|(at, _)| sentence.get(..at)) {
                Some(kept) => format!("{kept}{}", if sentence.ends_with('.') { "." } else { "" }),
                None => sentence.to_owned(),
            }
        })
        .collect()
}

/// Whether `lower` holds `not`, whitespace, then `for`, `to`, `a` or `an` as words, at `at`.
fn negates(lower: &str, at: usize) -> bool {
    let before = lower.get(..at).and_then(|b| b.chars().last());
    if before.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_') {
        return false;
    }
    let rest = lower.get(at + 3..).unwrap_or("");
    let next = rest.js_trim_start();
    if next.len() == rest.len() {
        return false;
    }
    let word: String = next
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect();
    matches!(word.as_str(), "for" | "to" | "a" | "an")
}

/// Whether a sentence of `duty` names an editing verb and, after it, what it edits.
fn edits(duty: &str) -> bool {
    duty.split('.').any(|sentence| {
        let w = words(sentence);
        w.iter()
            .position(|x| EDIT_VERBS.contains(&x.as_str()))
            .is_some_and(|at| {
                w.iter()
                    .skip(at + 1)
                    .any(|x| EDIT_OBJECTS.contains(&x.as_str()))
            })
    })
}

/// Whether an agent may edit, as `mayEdit`: a `tools` list may when it names an edit tool or `*`;
/// with none it inherits every tool, unless `disallowedTools` takes each edit tool away.
#[must_use]
pub fn may_edit(tools: &str, disallowed: &str) -> bool {
    let names = |s: &str| -> Vec<String> {
        s.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '*'))
            .filter(|x| !x.is_empty())
            .map(str::to_owned)
            .collect()
    };
    let granted = names(tools);
    if !granted.is_empty() {
        return granted
            .iter()
            .any(|t| t == "*" || EDIT_TOOLS.contains(&t.as_str()));
    }
    let denied = names(disallowed);
    !EDIT_TOOLS.iter().all(|t| denied.iter().any(|d| d == t))
}
