//! Installed criteria and their read evidence for every audit task (realm @nick/craft, #714).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use craft_review::prompts::{PromptContext, plugin_path, skills};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::state::Task;

/// The exact installed files a task needs, retained with its state across a submit.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rubric {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rubric_files: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rubric_missing: Vec<String>,
    /// The skills craft's own template for the task names: required whether or not the
    /// installation holds them, kept so a rebind against a moved installation requires them too.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rubric_skills: Vec<String>,
}

/// Local Markdown links are rule dependencies; anchors are in the file already read.
fn linked(text: &str, parent: &Path) -> Vec<PathBuf> {
    text.split("](")
        .skip(1)
        .filter_map(|s| s.split(')').next())
        .map(|s| s.split('#').next().unwrap_or(s))
        .filter(|s| s.ends_with(".md") && !s.contains("://"))
        .map(|s| parent.join(s))
        .collect()
}

fn read_file(path: &Path) -> std::io::Result<String> {
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use nix::fcntl::OFlag;
        use std::os::unix::fs::OpenOptionsExt;
        // Paths are already canonical; a replacement must not turn the open into a wait.
        options.custom_flags((OFlag::O_NOFOLLOW | OFlag::O_NONBLOCK).bits());
    }
    let file = options.open(path)?;
    if !file.metadata()?.is_file() {
        return Err(std::io::Error::other("rubric is not a regular file"));
    }
    std::io::read_to_string(file)
}

fn read_files(mut todo: Vec<PathBuf>, allowed: &Path) -> Rubric {
    let mut out = Rubric::default();
    let mut seen = BTreeSet::new();
    while let Some(path) = todo.pop() {
        let path = path.canonicalize().unwrap_or(path);
        if !seen.insert(path.clone()) {
            continue;
        }
        if !path.starts_with(allowed) {
            out.rubric_missing
                .push(format!("outside installed skills: {}", path.display()));
            continue;
        }
        match read_file(&path) {
            Ok(text) if !text.trim().is_empty() => {
                todo.extend(linked(&text, path.parent().unwrap_or(&path)));
                out.rubric_files.push(path.display().to_string());
            }
            _ => out.rubric_missing.push(path.display().to_string()),
        }
    }
    out.rubric_files.sort();
    out.rubric_missing.sort();
    out
}

/// What a task needs read: each skill `own` names — craft's own template's — and each skill the
/// rest of `prompt` names that the installation holds, beside the review rules.
fn required(ctx: &PromptContext, own: &[String], prompt: &str) -> Rubric {
    let Some(root) = ctx.craft_root.as_deref().filter(|s| !s.is_empty()) else {
        return Rubric {
            rubric_missing: vec!["craft installation root is unknown".into()],
            rubric_skills: own.to_vec(),
            ..Rubric::default()
        };
    };
    let root = Path::new(root);
    // A finding's prose ("the owning skill") names a rubric only where the installation holds
    // that skill; a skill the template names stays required, and missing, wherever it is gone.
    let mut names = own.to_vec();
    names.extend(skills::named(ctx, prompt));
    names.push("review-rules".into());
    let mut files: Vec<PathBuf> = names
        .iter()
        .map(|n| plugin_path(root, &format!("skills/{n}/SKILL.md")))
        .collect();
    for name in ["severity", "classes", "sweeps"] {
        files.push(plugin_path(root, &format!("skills/review-rules/{name}.md")));
    }
    let skills = plugin_path(root, "skills");
    let allowed = skills.canonicalize().unwrap_or(skills);
    Rubric {
        rubric_skills: own.to_vec(),
        ..read_files(files, &allowed)
    }
}

/// Whether `task` reads no rubric: a memory task.
fn unbound(task: &Task) -> bool {
    matches!(
        task.kind,
        crate::kind::AuditKind::Recall { .. }
            | crate::kind::AuditKind::Match
            | crate::kind::AuditKind::Rule
    )
}

/// Bind before dispatch; named and unnamed agents have the same requirements. `own` is the text
/// craft's own template gave the prompt, without what agents and tools wrote into it.
pub(crate) fn bind(ctx: &PromptContext, task: &mut Task, own: &str) {
    if unbound(task) {
        return;
    }
    task.marks.rubric_skills = skills::mentioned(own);
    rebind(ctx, task);
}

/// Binds `task` again against `ctx`'s installation, the skills its template named kept.
pub(crate) fn rebind(ctx: &PromptContext, task: &mut Task) {
    if unbound(task) {
        return;
    }
    let own = std::mem::take(&mut task.marks.rubric_skills);
    task.marks = required(ctx, &own, &task.prompt);
}

pub(super) fn block(rubric: &Rubric) -> String {
    if rubric.rubric_files.is_empty() && rubric.rubric_missing.is_empty() {
        return String::new();
    }
    let mut out = String::from(
        "\n\nSKILL FILES: read criteria only from the craft installation. Read every file below WHOLE, \
         including related rules, and list its exact absolute path in `rubricRead`. Never substitute \
         a project, configuration or other installation's copy. An unavailable or unread rubric \
         makes this task INCOMPLETE: set blocked.couldNotLook=true and explain in blocked.what; \
         do not judge without it. ",
    );
    out.push_str(skills::SESSION_SECTIONS);
    out.push_str(".\n");
    for file in &rubric.rubric_files {
        out.push_str(&format!("- `{file}`\n"));
    }
    for file in &rubric.rubric_missing {
        out.push_str(&format!(
            "- INCOMPLETE: required installed file unavailable: {file}\n"
        ));
    }
    out
}

/// Read evidence is the agent's attestation, not a tool trace; a project-copy path never counts.
pub(crate) fn unread(task: &Task, answer: &Value) -> Option<String> {
    if !task.marks.rubric_missing.is_empty() {
        return Some(format!(
            "INCOMPLETE: installed rubric unavailable: {}",
            task.marks.rubric_missing.join(", ")
        ));
    }
    let read = answer.get("rubricRead").and_then(Value::as_array);
    let missing: Vec<&str> = task
        .marks
        .rubric_files
        .iter()
        .filter(|p| !read.is_some_and(|a| a.iter().any(|v| v.as_str() == Some(p.as_str()))))
        .map(String::as_str)
        .collect();
    (!missing.is_empty()).then(|| {
        format!(
            "INCOMPLETE: installed rubric not read: {}",
            missing.join(", ")
        )
    })
}

#[cfg(test)]
mod tests;
