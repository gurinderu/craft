//! Each read file's blob at the head a round read, asked of git once per batch of paths.

use std::collections::BTreeMap;
use std::path::Path;

/// How many paths one `git ls-tree` is given, so its command line stays short.
const BATCH: usize = 200;

/// The blob of each of `paths` (repository-relative) at commit `head`, read in `cwd`; a path git
/// names no blob for — none at `head`, or git failed — is absent.
#[must_use]
pub fn at(cwd: &Path, head: &str, paths: &[&str]) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    if head.is_empty() {
        return out;
    }
    for batch in paths.chunks(BATCH) {
        let specs: Vec<String> = batch.iter().map(|p| format!(":(top,literal){p}")).collect();
        let mut args = vec!["ls-tree", "-r", "-z", "--full-tree", head, "--"];
        args.extend(specs.iter().map(String::as_str));
        let Ok(bytes) = crate::git::git_bytes(cwd, &args) else {
            continue;
        };
        out.extend(parse(&bytes));
    }
    out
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
    use super::parse;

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
