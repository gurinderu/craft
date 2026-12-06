//! The agent files directly under `.claude/agents` as discovery reads them, and those it could not
//! read: discovery passes an unread one over, the account of the reviewers new since an allowed
//! list names it (realm @nick/craft, nodes #916, #910). Only a file's name is ever named, cleaned to
//! an agent type's characters: nothing it holds is.

use std::io::ErrorKind;
use std::path::Path;

use super::frontmatter::{Definition, parse_definition};

/// What the directory held: the definitions read, by file name, and the files that could not be
/// read — `(the directory)` when the directory itself could not be.
#[derive(Debug, Default)]
pub(crate) struct AgentFiles {
    pub defs: Vec<Definition>,
    pub unread: Vec<String>,
}

/// What stands for the directory itself among the unread.
pub(crate) const THE_DIRECTORY: &str = "(the directory)";

/// The `*.md` files directly in `dir`: each regular file read, a directory (or a link to one)
/// passed over as discovery passes it, every other one — a broken link, a pipe, a file that could
/// not be read — named unread; none when `dir` is absent.
pub(crate) fn read_agent_files(dir: &Path) -> AgentFiles {
    let mut out = AgentFiles::default();
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == ErrorKind::NotFound => return out,
        Err(_) => {
            out.unread.push(THE_DIRECTORY.to_owned());
            return out;
        }
    };
    let mut files = Vec::new();
    for entry in entries {
        match entry {
            Ok(e) if e.path().extension().is_some_and(|x| x == "md") => files.push(e.path()),
            Ok(_) => {}
            Err(_) => out.unread.push(THE_DIRECTORY.to_owned()),
        }
    }
    files.sort();
    for p in files {
        let name = cleaned(&p.file_name().unwrap_or_default().to_string_lossy());
        match std::fs::metadata(&p) {
            Ok(m) if m.is_dir() => {}
            Ok(m) if m.is_file() => match std::fs::read_to_string(&p) {
                Ok(text) => {
                    let stem = p.file_stem().unwrap_or_default().to_string_lossy();
                    out.defs.push(parse_definition(&text, &stem));
                }
                Err(_) => out.unread.push(name),
            },
            _ => out.unread.push(name),
        }
    }
    out.unread.dedup();
    out
}

/// `name` held to an agent type's characters, each other one `?`, and to 80 of them.
fn cleaned(name: &str) -> String {
    name.chars()
        .take(80)
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | ':' | '-') {
                c
            } else {
                '?'
            }
        })
        .collect()
}

#[cfg(test)]
mod tests;
