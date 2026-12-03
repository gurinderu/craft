//! The scope an audit was asked for, `--path`, and a finding placed outside it (realm @nick/craft,
//! node #877). The dimensions judge the whole scope and read past it as context, and a lens traces
//! callers beyond its files, so a finding may name a file under none of the paths given: it stays
//! in the report, marked as outside the requested scope with the reason it is there, and is judged
//! as one inside it is — Medium and above verified, all counted in the verdict as usual: the mark
//! changes neither.

use std::path::{Path, PathBuf};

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

/// `p` with `/` for every separator.
fn slashed(p: &str) -> String {
    p.replace('\\', "/")
}

/// `file` relative to `root` when it lies under it.
fn within(root: &str, file: &str) -> Option<String> {
    let root = slashed(root);
    file.strip_prefix(root.trim_end_matches('/'))
        .and_then(|rest| rest.strip_prefix('/'))
        .map(str::to_owned)
}

/// The absolute `file` resolved: itself, or its directory when no such file is there.
fn resolve(file: &Path) -> Option<PathBuf> {
    file.canonicalize().ok().or_else(|| {
        let dir = file.parent()?.canonicalize().ok()?;
        Some(dir.join(file.file_name()?))
    })
}

/// The repository path of a finding's `file` under the repository at `root`: `/` its separator, no
/// leading `./`, and relative to the root when the agent named it absolute — the root as given or
/// as resolved, and the file as given or resolved ([`resolve`]), so a root reached through a symlink (`/var`
/// and `/private/var`) still holds it.
fn relative(root: &Path, file: &str) -> String {
    let file = slashed(file);
    let mut rest = file.as_str();
    while let Some(r) = rest.strip_prefix("./") {
        rest = r;
    }
    let roots: Vec<String> = [Some(root.to_owned()), root.canonicalize().ok()]
        .into_iter()
        .flatten()
        .map(|r| r.display().to_string())
        .collect();
    let resolved = Some(Path::new(rest))
        .filter(|p| p.is_absolute())
        .and_then(resolve)
        .map(|p| slashed(&p.display().to_string()));
    let files = std::iter::once(rest.to_owned()).chain(resolved);
    files
        .flat_map(|f| roots.iter().map(move |r| within(r, &f)))
        .flatten()
        .next()
        .unwrap_or_else(|| rest.to_owned())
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
