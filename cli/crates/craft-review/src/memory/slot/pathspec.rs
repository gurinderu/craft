//! Whether a changed file is one a lens's `git diff -- <pathspec>` shows, the pathspec as
//! [`crate::profile::Profile::pathspec`] spells it: shell-quoted words, each a `:(literal)` path,
//! a profile's glob, or a plain path; no word at all is the whole repository, as git reads it.

/// The words of `spec`, single quotes and the `'\''` escape taken off.
fn words(spec: &str) -> Vec<String> {
    let (mut out, mut cur, mut quoted, mut any) = (Vec::new(), String::new(), false, false);
    let mut chars = spec.chars();
    while let Some(c) = chars.next() {
        match c {
            '\'' => {
                quoted = !quoted;
                any = true;
            }
            '\\' if !quoted => cur.extend(chars.next()),
            c if c.is_whitespace() && !quoted => {
                if any || !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
                any = false;
            }
            c => cur.push(c),
        }
    }
    if any || !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Whether `path` matches the git wildcard `pat`, `*` and `?` crossing `/` as git's default
/// pathspec reads them.
fn wild(pat: &[char], path: &[char]) -> bool {
    match pat.split_first() {
        None => path.is_empty(),
        Some(('*', rest)) => {
            (0..=path.len()).any(|i| wild(rest, path.get(i..).unwrap_or_default()))
        }
        Some((p, rest)) => path
            .split_first()
            .is_some_and(|(c, more)| (*p == '?' || p == c) && wild(rest, more)),
    }
}

/// Whether `file` is `path` or lies under it.
fn under(file: &str, path: &str) -> bool {
    let path = path.trim_end_matches('/');
    file == path || file.strip_prefix(path).is_some_and(|r| r.starts_with('/'))
}

/// Whether `file`, repository-relative, is shown by the pathspec `spec`.
pub(crate) fn shows(spec: &str, file: &str) -> bool {
    let words = words(spec);
    words.is_empty()
        || words.iter().any(|w| match w.strip_prefix(":(literal)") {
            Some(path) => under(file, path),
            None if w.contains(['*', '?']) => {
                let (p, f): (Vec<char>, Vec<char>) = (w.chars().collect(), file.chars().collect());
                wild(&p, &f)
            }
            None => under(file, w),
        })
}

#[cfg(test)]
mod tests {
    use super::shows;
    use crate::profile::literal_pathspec;

    #[test]
    fn a_profiles_glob_shows_its_files_anywhere_and_no_other() {
        assert!(shows("'*.rs'", "src/deep/a.rs"));
        assert!(!shows("'*.rs'", "src/a.nix"));
        assert!(shows("'*.nix' 'flake.lock'", "flake.lock"));
        assert!(!shows("'*.nix' 'flake.lock'", "sub/flake.lockx"));
        assert!(shows("'a?.rs'", "ab.rs"));
    }

    #[test]
    fn a_literal_pathspec_shows_exactly_its_files_and_what_lies_under_them() {
        let spec = literal_pathspec(&["src/a.rs".into(), "it's/b.rs".into()]);
        assert!(shows(&spec, "src/a.rs"));
        assert!(shows(&spec, "it's/b.rs"));
        assert!(!shows(&spec, "src/a.rsx"));
        // Inside quotes a backslash is the file name's own, as the shell reads it.
        let odd = literal_pathspec(&["a\\b.rs".into()]);
        assert!(shows(&odd, "a\\b.rs"), "{odd}");
        assert!(!shows(&spec, "src/b.rs"));
        assert!(shows("':(literal)src'", "src/b.rs"));
        // A plain path, as a profile's glob may name a directory, is a prefix, not a pattern.
        assert!(shows("'src'", "src/b.rs"));
        assert!(!shows("'src'", "srcx/b.rs"));
    }

    #[test]
    fn words_split_on_spaces_outside_quotes_only() {
        assert!(shows("src docs", "src/a.rs"));
        assert!(shows("src docs", "docs/x"));
        assert!(!shows("src docs", "lib/a.rs"));
        let spaced = literal_pathspec(&["a b.rs".into()]);
        assert!(shows(&spaced, "a b.rs"), "{spaced}");
        assert!(!shows(&spaced, "b.rs"), "{spaced}");
    }

    #[test]
    fn no_pathspec_is_the_whole_repository() {
        assert!(shows("", "anything/at/all"));
        assert!(shows("  ", "x"));
    }
}
