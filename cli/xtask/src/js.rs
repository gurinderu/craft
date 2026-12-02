//! What the checks moved from JavaScript keep of its semantics, so a verdict does not change with the language:
//! `String.prototype.trim`'s whitespace, `length` in UTF-16 code units, a JavaScript regexp's `\s`, a file read as
//! Node reads it with `utf8`, and a path joined as `path.join` joins it.

use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

pub mod imports;

/// A regexp class matching what a JavaScript `\s` matches: Unicode's `White_Space` without U+0085, with U+FEFF.
pub const SPACE: &str = r"[[\s\x{FEFF}]--\x{85}]";

/// What a JavaScript `\s` and `trim` count as whitespace.
pub fn is_space(c: char) -> bool {
    (c.is_whitespace() && c != '\u{85}') || c == '\u{FEFF}'
}

/// `s.trim()`.
pub fn trim(s: &str) -> &str {
    s.trim_matches(is_space)
}

/// `s.length`: UTF-16 code units.
pub fn length(s: &str) -> usize {
    s.encode_utf16().count()
}

/// `fs.readFileSync(path, 'utf8')`: invalid UTF-8 replaced, not refused.
pub fn read(path: &Path) -> io::Result<String> {
    Ok(String::from_utf8_lossy(&fs::read(path)?).into_owned())
}

/// `path.join(base, rel)`: `.` and `..` folded as written, not through symlinks.
pub fn join(base: &Path, rel: &str) -> PathBuf {
    let mut out = PathBuf::new();
    for part in base.join(rel).components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push("..");
                }
            }
            other @ (Component::Prefix(_) | Component::RootDir | Component::Normal(_)) => {
                out.push(other);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use regex::Regex;

    use super::{SPACE, is_space, join, length, trim};

    #[test]
    fn whitespace_is_javascript_s() {
        assert_eq!(trim("\u{FEFF}\u{A0} a b\t\n\u{2028}"), "a b");
        assert_eq!(trim("\u{85}a\u{85}"), "\u{85}a\u{85}");
        assert!(is_space('\u{3000}') && !is_space('x'));
        let re = Regex::new(&format!("{SPACE}+")).unwrap();
        assert_eq!(re.replace_all("a \u{FEFF}\u{85}b", "_"), "a_\u{85}b");
    }

    #[test]
    fn length_counts_utf16_units() {
        assert_eq!(length("a😀é"), 4);
    }

    #[test]
    fn join_folds_dots_lexically() {
        assert_eq!(
            join(Path::new("/a/b"), "../c/./d.md"),
            Path::new("/a/c/d.md")
        );
        assert_eq!(join(Path::new("a"), "../../x"), Path::new("../x"));
        assert_eq!(join(Path::new("/a"), "b"), Path::new("/a/b"));
    }
}
