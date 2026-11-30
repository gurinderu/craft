use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

use crate::scratch::{Ran, dir};

type Run = fn(&Path, &[&str]) -> Ran;

fn refused(run: Run, root: &Path, into: &Path) {
    let ran = run(root, &["--lay", into.to_str().unwrap()]);
    assert_eq!(ran.code, 1, "unexpected success: {}", ran.out);
    assert!(ran.out.is_empty());
    assert!(!ran.err.is_empty());
}

pub(super) fn fresh(root: &Path, host: &str, manifest: &str, run: Run) {
    let scratch = dir();
    let into = scratch.path().join("new/parent");
    let package = into.join(host);
    let ran = run(root, &["--lay", into.to_str().unwrap()]);
    assert_eq!(ran.code, 0, "{}", ran.err);
    assert_eq!(ran.out, format!("{}\n", package.display()));
    let file = package.join(manifest);
    assert!(file.is_file());
    let stale = package.join("stale");
    fs::write(&stale, "keep stale").unwrap();
    fs::write(&file, "keep manifest").unwrap();
    refused(run, root, &into);
    assert_eq!(fs::read_to_string(stale).unwrap(), "keep stale");
    assert_eq!(fs::read_to_string(&file).unwrap(), "keep manifest");

    let sentinel = scratch.path().join("sentinel");
    fs::write(&sentinel, "untouched").unwrap();
    fs::remove_file(&file).unwrap();
    symlink(&sentinel, &file).unwrap();
    refused(run, root, &into);
    assert_eq!(fs::read_to_string(sentinel).unwrap(), "untouched");
    assert!(file.is_symlink());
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
