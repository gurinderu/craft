//! A two-crate workspace whose change unit mode slices by crate.
#![allow(dead_code, reason = "each test crate uses its own part of these")]

use super::git;

/// A body of `n` lines, so the numstat weighs each file.
pub fn body(n: usize) -> String {
    (0..n).map(|i| format!("pub fn f{i}() {{}}\n")).collect()
}

/// A workspace of `crates/a` (`core-a`) and `crates/b`, which depends on it, with `per_crate` files
/// of `lines` lines changed in each after `origin/main`.
///
/// # Panics
/// When the directory or git fails.
#[must_use]
pub fn workspace(per_crate: usize, lines: usize) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    git(d, &["init", "-q", "-b", "main"]);
    let write = |p: &str, text: &str| {
        let path = d.join(p);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write(
        "Cargo.toml",
        "[workspace]\nmembers = [\"crates/a\", \"crates/b\"]\n",
    );
    write("crates/a/Cargo.toml", "[package]\nname = \"core-a\"\n");
    write(
        "crates/b/Cargo.toml",
        "[package]\nname = \"b\"\n[dependencies]\ncore-a = { path = \"../a\" }\n",
    );
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "init"]);
    git(d, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    for c in ["a", "b"] {
        for i in 0..per_crate {
            write(&format!("crates/{c}/src/f{i}.rs"), &body(lines));
        }
    }
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "feat: f everywhere"]);
    dir
}
