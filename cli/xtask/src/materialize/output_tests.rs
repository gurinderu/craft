use std::fs;
use std::os::unix::ffi::OsStringExt;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;

use crate::scratch::{Ran, dir};

/// This repository's own line-ending rule, which the fixtures' checkouts hold as it does.
pub(super) const RULE: &str = include_str!("../../../../.gitattributes");

type Run = fn(&Path, &[&str]) -> Ran;

fn refused(run: Run, root: &Path, into: &Path) {
    let ran = run(root, &["--lay", into.to_str().unwrap()]);
    assert_eq!(ran.code, 1, "unexpected success: {}", ran.out);
    assert!(ran.out.is_empty());
    assert!(!ran.err.is_empty());
}

fn laid(run: Run, root: &Path, into: &Path, host: &str) {
    let ran = run(root, &["--lay", into.to_str().unwrap()]);
    assert_eq!(ran.code, 0, "{}", ran.err);
    assert_eq!(ran.out, format!("{}\n", into.join(host).display()));
}

/// Every entry under `dir`, by relative path, with its bytes or link target, so two snapshots compare whole.
pub(super) fn snapshot(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(at) = todo.pop() {
        for entry in fs::read_dir(&at).unwrap() {
            let path = entry.unwrap().path();
            let rel = path.strip_prefix(dir).unwrap().display().to_string();
            let meta = fs::symlink_metadata(&path).unwrap();
            if meta.file_type().is_symlink() {
                out.push((
                    rel,
                    fs::read_link(&path).unwrap().into_os_string().into_vec(),
                ));
            } else if meta.is_dir() {
                out.push((rel, Vec::new()));
                todo.push(path);
            } else {
                out.push((rel, fs::read(&path).unwrap()));
            }
        }
    }
    out.sort();
    out
}

/// Every file under `dir`, links followed, those to directories too: its relative path, its bytes and its executable
/// bits.
pub(super) fn files_in(dir: &Path) -> Vec<(String, Vec<u8>, u32)> {
    let mut out = Vec::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(at) = todo.pop() {
        for entry in fs::read_dir(&at).unwrap() {
            let path = entry.unwrap().path();
            let meta = fs::metadata(&path).unwrap();
            if meta.is_dir() {
                todo.push(path);
            } else {
                let rel = path.strip_prefix(dir).unwrap().display().to_string();
                let bits = meta.permissions().mode() & 0o111;
                out.push((rel, fs::read(&path).unwrap(), bits));
            }
        }
    }
    out.sort();
    out
}

/// `root`'s `input` moved out of the checkout and linked back; the directory that now holds it.
pub(super) fn moved_out(root: &Path, input: &str) -> tempfile::TempDir {
    let outside = dir();
    let (inside, moved) = (root.join(input), outside.path().join("moved"));
    fs::copy(&inside, &moved).unwrap();
    fs::remove_file(&inside).unwrap();
    symlink(&moved, &inside).unwrap();
    outside
}

pub(super) fn fresh(root: &Path, host: &str, manifest: &str, run: Run) {
    let scratch = dir();
    let alias = scratch.path().join("alias");
    let real = scratch.path().join("real");
    fs::create_dir(&real).unwrap();
    symlink(&real, &alias).unwrap();
    let into = alias.join("new/parent");
    let package = into.join(host);
    laid(run, root, &into, host);
    assert!(package.join(manifest).is_file());
    assert_eq!(fs::read_dir(&into).unwrap().count(), 1, "no stage left");
}

/// A destination that is itself a link is refused, its target untouched and nothing laid.
pub(super) fn linked(root: &Path, host: &str, run: Run) {
    let scratch = dir();
    let outside = scratch.path().join("outside");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("sentinel"), "untouched").unwrap();
    let file = scratch.path().join("file");
    fs::write(&file, "untouched").unwrap();
    let into = scratch.path().join("into");
    fs::create_dir(&into).unwrap();
    let package = into.join(host);
    for target in [&outside, &file] {
        let before = snapshot(scratch.path());
        symlink(target, &package).unwrap();
        refused(run, root, &into);
        assert!(package.is_symlink());
        fs::remove_file(&package).unwrap();
        assert_eq!(snapshot(scratch.path()), before);
    }
}

/// A layout that fails part way leaves nothing behind; the same command then succeeds.
pub(super) fn retry(root: &Path, host: &str, needed: &str, manifest: &str, run: Run) {
    let scratch = dir();
    let into = scratch.path();
    let source = root.join(needed);
    let saved = fs::read(&source).unwrap();
    fs::remove_file(&source).unwrap();
    refused(run, root, into);
    assert_eq!(fs::read_dir(into).unwrap().count(), 0, "nothing left");
    fs::write(source, saved).unwrap();
    laid(run, root, into, host);
    assert!(into.join(host).join(manifest).is_file());
    assert_eq!(fs::read_dir(into).unwrap().count(), 1);
}

/// A destination that holds content, `plant` filling it, is refused by its path, nothing in it or beside it touched.
pub(super) fn foreign(root: &Path, host: &str, run: Run, plant: impl FnOnce(&Path)) {
    let scratch = dir();
    let into = scratch.path().join("into");
    let package = into.join(host);
    fs::create_dir_all(&package).unwrap();
    plant(&package);
    occupied(run, root, scratch.path(), &into, host);
}

/// Laying under `into` is refused by the path of its `host` child, every entry under `keep` left byte for byte.
pub(super) fn occupied(run: Run, root: &Path, keep: &Path, into: &Path, host: &str) {
    let before = snapshot(keep);
    let ran = run(root, &["--lay", into.to_str().unwrap()]);
    assert_eq!(ran.code, 1, "unexpected success: {}", ran.out);
    let package = into.join(host).display().to_string();
    assert!(ran.err.contains(&package), "{}", ran.err);
    assert!(
        ran.err.contains("remove it or choose another directory"),
        "{}",
        ran.err
    );
    assert_eq!(snapshot(keep), before);
}

/// An empty directory at the destination is taken: there is nothing in it to lose.
pub(super) fn empty(root: &Path, host: &str, manifest: &str, run: Run) {
    let scratch = dir();
    let into = scratch.path();
    fs::create_dir(into.join(host)).unwrap();
    laid(run, root, into, host);
    assert!(into.join(host).join(manifest).is_file());
    assert_eq!(fs::read_dir(into).unwrap().count(), 1, "no stage left");
}

pub(super) fn overlap(root: &Path, host: &str, run: Run) {
    let scratch = dir();
    let alias = scratch.path().join("alias");
    symlink(root.join("skills"), &alias).unwrap();
    let missing = alias.join("new");
    refused(run, root, &missing);
    assert!(
        !missing.exists(),
        "even the requested parent must stay absent"
    );

    let package = scratch.path().join(host);
    let delivery = root.join("integrations").join(host);
    symlink(&delivery, &package).unwrap();
    let source = delivery.join(if host == "opencode" {
        "plugin/index.ts"
    } else {
        ".claude-plugin/plugin.json"
    });
    let before = fs::read(&source).unwrap();
    refused(run, root, scratch.path());
    assert_eq!(fs::read(source).unwrap(), before);
    assert!(package.is_symlink());
    assert_eq!(fs::read_link(package).unwrap(), delivery);
}
