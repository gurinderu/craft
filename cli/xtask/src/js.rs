//! What the checks moved from JavaScript keep of its semantics, so a verdict does not change with the language:
//! `String.prototype.trim`'s whitespace and a file read as Node reads it with `utf8`.

use std::fs;
use std::io;
use std::path::Path;

/// What a JavaScript `\s` and `trim` count as whitespace.
pub fn is_space(c: char) -> bool {
    (c.is_whitespace() && c != '\u{85}') || c == '\u{FEFF}'
}

/// `s.trim()`.
pub fn trim(s: &str) -> &str {
    s.trim_matches(is_space)
}

/// `fs.readFileSync(path, 'utf8')`: invalid UTF-8 replaced, not refused.
pub fn read(path: &Path) -> io::Result<String> {
    Ok(String::from_utf8_lossy(&fs::read(path)?).into_owned())
}

#[cfg(test)]
mod tests {
    use super::{is_space, trim};

    #[test]
    fn whitespace_is_javascript_s() {
        assert_eq!(trim("\u{FEFF}\u{A0} a b\t\n\u{2028}"), "a b");
        assert_eq!(trim("\u{85}a\u{85}"), "\u{85}a\u{85}");
        assert!(is_space('\u{3000}') && !is_space('x'));
    }
}
