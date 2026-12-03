//! Whether a refused tool use was aimed at a task's own files — its prompt, the copy of it the
//! task's agent is pointed at, its schema — however its target spells them: whole, as a word of a
//! command as a shell reads it (quoted, a space in it), from `~`, relative to the directory its
//! tool uses ran in, or through a symlink; never a file whose name merely opens with one of theirs
//! (realm @nick/craft, node #857).

use std::path::{Component, Path, PathBuf};

use super::super::super::host::prompt_copy;
use super::super::super::task::Task;

/// A task's own files, resolved.
pub(super) struct Own {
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
            resolved: files.iter().map(|f| resolved(f)).collect(),
        }
    }

    /// Whether `target` — a path, a command or a pattern — names one of them, whole (a path with a
    /// space in it is one target) or by one of its [`words`]; `cwd`, where its tool use ran; `home`,
    /// what `~` stands for.
    pub(super) fn named_in(&self, target: &str, cwd: &Path, home: Option<&Path>) -> bool {
        std::iter::once(target.trim().to_owned())
            .chain(words(target))
            .filter(|w| !w.is_empty())
            .any(|w| self.resolved.contains(&resolved(&spelled(&w, cwd, home))))
    }
}

/// What ends a word outside quotes, beside whitespace.
const SEPARATORS: [char; 9] = ['=', ';', '|', '&', '<', '>', '(', ')', '`'];

/// The words of `target` as a shell reads them: split at whitespace and at [`SEPARATORS`] outside
/// quotes; single quotes keep all to the next one, double quotes to the next unescaped one, and a
/// backslash outside single quotes keeps the next character — so `'/my runs/t.md'` is one word and
/// `'it'\''s'` is `it's`.
fn words(target: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut chars = target.chars();
    while let Some(c) = chars.next() {
        match c {
            '\'' => word.extend(chars.by_ref().take_while(|&q| q != '\'')),
            '"' => double_quoted(&mut chars, &mut word),
            '\\' => word.extend(chars.next()),
            c if c.is_whitespace() || SEPARATORS.contains(&c) => {
                if !word.is_empty() {
                    words.push(std::mem::take(&mut word));
                }
            }
            c => word.push(c),
        }
    }
    words.push(word);
    words
}

/// The rest of a double-quoted part of a word, onto `word`, past its closing quote.
fn double_quoted(chars: &mut std::str::Chars<'_>, word: &mut String) {
    while let Some(c) = chars.next() {
        match c {
            '"' => return,
            '\\' => word.extend(chars.next()),
            c => word.push(c),
        }
    }
}

/// The path `word` spells: `~/…` under `home`, a relative one under `cwd`. `~` alone is a directory,
/// never a task's file.
fn spelled(word: &str, cwd: &Path, home: Option<&Path>) -> PathBuf {
    match (word.strip_prefix('~'), home) {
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
