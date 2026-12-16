//! Each read file's blob at the head a round read, asked of git once per batch of paths.

use std::collections::BTreeMap;
use std::path::Path;

/// How many paths one `git ls-tree` is given, so its command line stays short.
const BATCH: usize = 200;

/// The blobs git named, by path, and why it named none for the paths of each batch it failed on.
#[derive(Debug, Default)]
pub struct Blobs {
    pub by_path: BTreeMap<String, String>,
    /// How many paths each failed batch held, and git's error.
    pub failed: Vec<(usize, String)>,
}

/// The blob of each of `paths` (repository-relative) at commit `head`, read in `cwd`; a path git
/// names no blob for — none at `head` — is absent, and a batch git failed on is said in `failed`.
#[must_use]
pub fn at(cwd: &Path, head: &str, paths: &[&str]) -> Blobs {
    let mut out = Blobs::default();
    if head.is_empty() {
        if !paths.is_empty() {
            out.failed
                .push((paths.len(), "the run names no head".into()));
        }
        return out;
    }
    for batch in paths.chunks(BATCH) {
        let specs: Vec<String> = batch.iter().map(|p| format!(":(top,literal){p}")).collect();
        let mut args = vec!["ls-tree", "-r", "-z", "--full-tree", head, "--"];
        args.extend(specs.iter().map(String::as_str));
        match crate::git::git_bytes(cwd, &args) {
            Ok(bytes) => out.by_path.extend(parse(&bytes)),
            Err(e) => out
                .failed
                .push((batch.len(), crate::plain::line(&e.to_string()))),
        }
    }
    out
}

impl Blobs {
    /// The degraded note naming what git failed to say; `None` when it said all.
    #[must_use]
    pub fn note(&self) -> Option<String> {
        let paths: usize = self.failed.iter().map(|(n, _)| n).sum();
        let why: Vec<&str> = self.failed.iter().map(|(_, w)| w.as_str()).collect();
        (paths > 0).then(|| {
            format!(
                "the read ledger holds no blob for {paths} file(s) git could not list at the head ({}): \
                 a later round keeps their reads rather than take them as read",
                why.join("; ")
            )
        })
    }
}

/// `<mode> blob <sha>\t<path>` records, NUL-terminated, as path → sha; other objects left out.
fn parse(bytes: &[u8]) -> impl Iterator<Item = (String, String)> + '_ {
    bytes.split(|b| *b == 0).filter_map(|rec| {
        let text = std::str::from_utf8(rec).ok()?;
        let (meta, path) = text.split_once('\t')?;
        let mut words = meta.split(' ');
        let (_, kind, sha) = (words.next()?, words.next()?, words.next()?);
        (kind == "blob").then(|| (path.to_owned(), sha.to_owned()))
    })
}

#[cfg(test)]
mod tests {
    use super::{at, parse};

    #[test]
    fn a_head_git_cannot_list_is_said_and_names_no_blob() {
        let dir = tempfile::tempdir().unwrap();
        let blobs = at(
            dir.path(),
            "0123456789abcdef0123456789abcdef01234567",
            &["a.rs", "b.rs"],
        );
        assert!(blobs.by_path.is_empty());
        let note = blobs.note().unwrap();
        assert!(
            note.starts_with("the read ledger holds no blob for 2 file(s)"),
            "{note}"
        );
        assert!(
            at(dir.path(), "", &["a.rs"])
                .note()
                .unwrap()
                .contains("names no head")
        );
        assert!(at(dir.path(), "", &[]).note().is_none());
    }

    #[test]
    fn blobs_are_read_by_path_and_other_objects_left_out() {
        let raw =
            b"100644 blob aaa\tsrc/a b.rs\x00160000 commit ccc\tsub\x00100755 blob bbb\tx.sh\x00";
        let got: Vec<_> = parse(raw).collect();
        assert_eq!(
            got,
            vec![
                ("src/a b.rs".to_owned(), "aaa".to_owned()),
                ("x.sh".to_owned(), "bbb".to_owned())
            ]
        );
    }
}
