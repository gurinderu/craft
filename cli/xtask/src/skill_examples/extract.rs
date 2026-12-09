//! The rust blocks of a Markdown file: each fenced block whose info string's first word is `rust`, its body with
//! the fence's indentation taken off, and where it stands.

use std::fs;
use std::io;
use std::path::Path;

/// One ```` ```rust ```` block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    /// The Markdown file, from the repository root.
    pub file: String,
    /// The fence's line, 1-based; the body starts on the next.
    pub line: usize,
    /// The info string's words after `rust` (`ignore`, `compile_fail`, `E0382`, …).
    pub attrs: Vec<String>,
    /// The body's lines.
    pub body: Vec<String>,
}

impl Block {
    /// The Markdown line, 1-based, of the body's line `i` (0-based).
    pub fn md_line(&self, i: usize) -> usize {
        self.line + 1 + i
    }

    /// Where the block stands, as `file:line`.
    pub fn at(&self) -> String {
        format!("{}:{}", self.file, self.line)
    }
}

/// An opening fence: its indentation, its marker (a run of three or more backticks or tildes) and its info string.
fn fence(line: &str) -> Option<(usize, &str, &str)> {
    let rest = line.trim_start_matches(' ');
    let indent = line.len() - rest.len();
    let ch = rest.chars().next().filter(|c| *c == '`' || *c == '~')?;
    let run = rest.len() - rest.trim_start_matches(ch).len();
    (indent <= 3 && run >= 3)
        .then(|| rest.split_at(run))
        .map(|(marker, info)| (indent, marker, info.trim()))
}

/// Whether `line` closes a fence opened by `marker`: the same character, at least as many, nothing after.
fn closes(line: &str, marker: &str) -> bool {
    let rest = line.trim_start_matches(' ');
    let Some(ch) = marker.chars().next() else {
        return false;
    };
    let run = rest.len() - rest.trim_start_matches(ch).len();
    line.len() - rest.len() <= 3
        && run >= marker.len()
        && rest.get(run..).is_some_and(|t| t.trim().is_empty())
}

/// The info string's words: `rust,ignore` and `rust ignore` alike.
fn words(info: &str) -> Vec<String> {
    info.split([',', ' ', '\t'])
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect()
}

/// `line` with up to `indent` leading spaces taken off.
fn unindent(line: &str, indent: usize) -> String {
    let spaces = line.len() - line.trim_start_matches(' ').len();
    line.get(spaces.min(indent)..)
        .unwrap_or_default()
        .to_owned()
}

/// Every rust block of `text`, the Markdown file `file`. A block left open runs to the end of the file, as
/// `CommonMark` reads it.
pub fn blocks(file: &str, text: &str) -> Vec<Block> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(line) = lines.get(i) {
        let Some((indent, marker, info)) = fence(line) else {
            i += 1;
            continue;
        };
        let end = (i + 1..lines.len())
            .find(|&j| lines.get(j).is_some_and(|l| closes(l, marker)))
            .unwrap_or(lines.len());
        let mut info = words(info).into_iter();
        if info.next().as_deref() == Some("rust") {
            out.push(Block {
                file: file.to_owned(),
                line: i + 1,
                attrs: info.collect(),
                body: lines
                    .get(i + 1..end)
                    .unwrap_or_default()
                    .iter()
                    .map(|l| unindent(l, indent))
                    .collect(),
            });
        }
        i = end + 1;
    }
    out
}

/// Every Markdown file under `dir`, from `root`, sorted.
fn markdown(root: &Path, dir: &Path, out: &mut Vec<String>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            markdown(root, &path, out)?;
        } else if path.extension().is_some_and(|e| e == "md") {
            let rel = path.strip_prefix(root).unwrap_or(&path);
            out.push(rel.to_string_lossy().replace('\\', "/"));
        }
    }
    Ok(())
}

/// Every rust block of the Markdown files under `dir`, by file.
pub fn skills(root: &Path, dir: &str) -> io::Result<Vec<Block>> {
    let mut files = Vec::new();
    markdown(root, &root.join(dir), &mut files)?;
    files.sort();
    let mut out = Vec::new();
    for file in files {
        let text = fs::read_to_string(root.join(&file))
            .map_err(|e| io::Error::new(e.kind(), format!("{file}: {e}")))?;
        out.extend(blocks(&file, &text));
    }
    Ok(out)
}
