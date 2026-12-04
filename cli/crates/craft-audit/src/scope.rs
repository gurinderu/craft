//! The scope an audit was asked for, `--path`, and a finding placed outside it (realm @nick/craft,
//! node #877). The dimensions judge the whole scope and read past it as context, and a lens traces
//! callers beyond its files, so a finding may name a file under none of the paths given: it stays
//! in the report, marked as outside the requested scope with the reason it is there, and is judged
//! as one inside it is — Medium and above verified, all counted in the verdict as usual: the mark
//! changes neither.

use std::path::Path;

use serde_json::{Map, Value};

use crate::state::AuditState;

/// The field a settled finding outside the requested scope carries: why it is reported.
pub const OUTSIDE: &str = "outsideScope";

/// `p` as a repository path: `/` its separator, `.` and `..` resolved lexically — a `..` past the
/// start of a relative path kept, as it leaves the root — and no empty part, so `./src/` reads
/// `src` and `.` reads "", the whole repository. Nothing is opened: an absolute path stays one.
fn normal(p: &str) -> String {
    let p = p.replace('\\', "/");
    let absolute = p.starts_with('/');
    let mut parts: Vec<&str> = Vec::new();
    for part in p.split('/') {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|l| *l != "..") => {
                parts.pop();
            }
            ".." if absolute => {}
            other => parts.push(other),
        }
    }
    let joined = parts.join("/");
    if absolute {
        format!("/{joined}")
    } else {
        joined
    }
}

/// Whether the repository path `file` lies under `path`, a path from the repository root as
/// `--path` takes it ([`normal`] first): the path itself, or a file in the directory it names;
/// every file when it names the root.
#[must_use]
pub fn under(path: &str, file: &str) -> bool {
    let path = normal(path);
    path.is_empty()
        || file == path
        || file
            .strip_prefix(path.as_str())
            .is_some_and(|rest| rest.starts_with('/'))
}

/// The repository path of a finding's `file` under the repository at `root` ([`normal`]), made
/// relative to the root when the agent named it absolute — the root as given or as resolved, so a
/// run whose root was reached through a symlink still holds a file named under its target. Only
/// the root is resolved: a file is never opened, so one named through another alias of the root
/// reads as outside it.
fn relative(root: &Path, file: &str) -> String {
    let file = normal(file);
    [Some(root.to_owned()), root.canonicalize().ok()]
        .into_iter()
        .flatten()
        .map(|r| normal(&r.display().to_string()))
        .find_map(|r| {
            file.strip_prefix(r.as_str())
                .and_then(|rest| rest.strip_prefix('/'))
                .map(str::to_owned)
        })
        .unwrap_or(file)
}

/// Why the finding `f` of the run `s` is reported though it lies outside the paths the run was
/// given; `None` when the run was given none, the finding names no file, or its file lies under one.
#[must_use]
pub fn outside(s: &AuditState, f: &Value) -> Option<String> {
    let file = f.get("file").and_then(Value::as_str).unwrap_or_default();
    let file = relative(&s.cwd, file);
    let file = file.as_str();
    if s.args.paths.is_empty() || file.is_empty() || s.args.paths.iter().any(|p| under(p, file)) {
        return None;
    }
    let source = f.get("source").and_then(Value::as_str).unwrap_or_default();
    let who = if crate::prompts::ships(source) {
        format!("the {source} dimension judges the whole scope and reads past it as context")
    } else {
        format!("`{source}` traced the code it judged past the files it was given")
    };
    let paths: Vec<String> = s.args.paths.iter().map(|p| format!("`{p}`")).collect();
    Some(format!(
        "`{file}` is under none of the paths given ({}); {who}, and placed it there. Kept and judged as a finding in scope is: Medium and above verified, all counted in the verdict as usual.",
        paths.join(", ")
    ))
}

/// The settled findings of `s`, each outside the requested scope carrying why in [`OUTSIDE`].
#[must_use]
pub fn mark(s: &AuditState, settled: Vec<Value>) -> Vec<Value> {
    settled
        .into_iter()
        .map(|f| match outside(s, &f) {
            Some(why) => {
                let mut o: Map<String, Value> = f.as_object().cloned().unwrap_or_default();
                o.insert(OUTSIDE.into(), Value::String(why));
                Value::Object(o)
            }
            None => f,
        })
        .collect()
}

#[cfg(test)]
mod tests;
