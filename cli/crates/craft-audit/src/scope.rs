//! The scope an audit was asked for, `--path`, and a finding placed outside it (realm @nick/craft,
//! node #860). The dimensions judge the whole scope and read past it as context, and a lens traces
//! callers beyond its files, so a finding may name a file under none of the paths given: it stays
//! in the report, marked as outside the requested scope with the reason it is there, and is
//! verified and counted in the verdict as one inside it is — the mark changes neither.

use serde_json::{Map, Value};

use crate::state::AuditState;

/// The field a settled finding outside the requested scope carries: why it is reported.
pub const OUTSIDE: &str = "outsideScope";

/// Whether the repository path `file` lies under `path`, a path from the repository root as
/// `--path` takes it: the path itself, or a file in the directory it names.
#[must_use]
pub fn under(path: &str, file: &str) -> bool {
    let path = path.trim_end_matches('/');
    file == path
        || file
            .strip_prefix(path)
            .is_some_and(|rest| rest.starts_with('/'))
}

/// The repository path of a finding's `file`: as given, or relative to `root` when the agent named
/// it absolute.
fn relative<'a>(root: &str, file: &'a str) -> &'a str {
    let root = root.trim_end_matches('/');
    file.strip_prefix(root)
        .and_then(|rest| rest.strip_prefix('/'))
        .unwrap_or(file)
}

/// Why the finding `f` of the run `s` is reported though it lies outside the paths the run was
/// given; `None` when the run was given none, the finding names no file, or its file lies under one.
#[must_use]
pub fn outside(s: &AuditState, f: &Value) -> Option<String> {
    let file = f.get("file").and_then(Value::as_str).unwrap_or_default();
    let root = s.cwd.display().to_string();
    let file = relative(&root, file);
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
        "`{file}` is under none of the paths given ({}); {who}, and placed it there. Kept, verified and counted in the verdict as a finding in scope is.",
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
