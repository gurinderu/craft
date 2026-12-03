//! Whether a refused tool use was aimed at a task's own files — its prompt, the copy of it the
//! task's agent is pointed at, its schema — however its target spells them: as written, inside a
//! command, from `~`, relative to the directory its tool uses ran in, or through a symlink (realm
//! @nick/craft, node #857).

use std::path::{Component, Path, PathBuf};

use super::super::super::host::prompt_copy;
use super::super::super::task::Task;

/// A task's own files, as written and as resolved.
pub(super) struct Own {
    written: Vec<String>,
    resolved: Vec<PathBuf>,
}

impl Own {
    pub(super) fn of(task: &Task) -> Self {
        let files = [
            task.prompt_file.clone(),
            prompt_copy(&task.prompt_file),
            task.schema_file.clone(),
        ];
        Self {
            written: files.iter().map(|f| f.display().to_string()).collect(),
            resolved: files.iter().map(|f| resolved(f)).collect(),
        }
    }

    /// Whether `target` — a path, a command or a pattern — names one of them; `cwd`, where its tool
    /// use ran; `home`, what `~` stands for.
    pub(super) fn named_in(&self, target: &str, cwd: &Path, home: Option<&Path>) -> bool {
        self.written.iter().any(|f| target.contains(f.as_str()))
            || words(target).any(|w| self.resolved.contains(&resolved(&spelled(w, cwd, home))))
    }
}

/// The words of `target` that may be paths: split at whitespace and at a shell's separators, each
/// out of its quotes.
fn words(target: &str) -> impl Iterator<Item = &str> {
    target
        .split(|c: char| c.is_whitespace() || matches!(c, '=' | ';' | '|' | '&' | '<' | '>'))
        .map(|w| w.trim_matches(|c| matches!(c, '\'' | '"' | '`' | '(' | ')')))
        .filter(|w| !w.is_empty())
}

/// The path `word` spells: `~` or `~/…` under `home`, a relative one under `cwd`.
fn spelled(word: &str, cwd: &Path, home: Option<&Path>) -> PathBuf {
    match (word.strip_prefix('~'), home) {
        (Some(""), Some(home)) => home.to_path_buf(),
        (Some(rest), Some(home)) if rest.starts_with('/') => {
            home.join(rest.trim_start_matches('/'))
        }
        _ => cwd.join(word),
    }
}

/// `path` with its symlinks followed where it exists, else with `.` and `..` applied as written.
fn resolved(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| {
        let mut out = PathBuf::new();
        for c in path.components() {
            match c {
                Component::CurDir => {}
                Component::ParentDir => {
                    out.pop();
                }
                other @ (Component::Prefix(_) | Component::RootDir | Component::Normal(_)) => {
                    out.push(other);
                }
            }
        }
        out
    })
}

#[cfg(test)]
#[path = "own_tests.rs"]
mod tests;
