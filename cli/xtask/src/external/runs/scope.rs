//! Which files a run reviewed: those under its `path` pathspec and not among its `uncoveredFiles`.

use regex::Regex;

use super::Run;

/// Whether `file` is under the record's `path` pathspec: a plain path covers itself and everything below it; one
/// with `*` or `?` is matched as a glob, and what it names covers everything below it too. `**/` is any directories
/// (none included), `**` anything, `*` and `?` within one segment.
pub fn in_pathspec(spec: &str, file: &str) -> bool {
    if spec.is_empty() {
        return true;
    }
    if !spec.contains(['*', '?']) {
        return file == spec || file.starts_with(&format!("{spec}/"));
    }
    let mut body = String::new();
    let mut rest = spec;
    while !rest.is_empty() {
        let (fragment, len) = match rest {
            r if r.starts_with("**/") => ("(?:.*/)?", 3),
            r if r.starts_with("**") => (".*", 2),
            r if r.starts_with('*') => ("[^/]*", 1),
            r if r.starts_with('?') => ("[^/]", 1),
            r => {
                let end = r.find(['*', '?']).unwrap_or(r.len());
                body.push_str(&regex::escape(r.get(..end).unwrap_or_default()));
                rest = r.get(end..).unwrap_or_default();
                continue;
            }
        };
        body.push_str(fragment);
        rest = rest.get(len..).unwrap_or_default();
    }
    Regex::new(&format!("^{body}(?:/.*)?$")).is_ok_and(|re| re.is_match(file))
}

/// Whether the run reviewed `file`: inside its `path` pathspec (the whole repository when empty; a finding with no
/// file only then) and not among its `uncoveredFiles`. Liveness (`dead`) and delta scope (`delta`: it names no files
/// it reviewed) are separate; an empty ledger still covers.
pub fn reviewed(r: &Run, file: Option<&str>) -> bool {
    let Some(file) = file else {
        return r.scope.is_empty();
    };
    in_pathspec(&r.scope, file) && !r.uncovered.iter().any(|u| u.as_str() == Some(file))
}
