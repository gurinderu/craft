//! The scratch crate laid out for cargo.

#[test]
fn lays_the_crate_keeps_an_unchanged_file_and_drops_a_block_gone() {
    use super::super::cargo::{CRATE, Target, lay};
    use crate::scratch::{dir, put};
    let (root, out) = (dir(), dir());
    put(root.path(), &format!("{CRATE}/Cargo.toml"), "[package]");
    put(root.path(), &format!("{CRATE}/Cargo.lock"), "# lock");
    let target = |name: &str, text: &str| Target {
        name: name.to_owned(),
        text: text.to_owned(),
    };
    lay(
        root.path(),
        out.path(),
        &[target("a", "fn a() {}"), target("b", "fn b() {}")],
    )
    .unwrap();
    let a = out.path().join("tests/a.rs");
    // Dated far back, so a rewrite shows on any filesystem's clock.
    let old = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000);
    std::fs::File::options()
        .write(true)
        .open(&a)
        .unwrap()
        .set_modified(old)
        .unwrap();
    lay(root.path(), out.path(), &[target("a", "fn a() {}")]).unwrap();
    assert_eq!(std::fs::metadata(&a).unwrap().modified().unwrap(), old);
    assert!(!out.path().join("tests/b.rs").exists());
    assert_eq!(
        std::fs::read_to_string(out.path().join("Cargo.lock")).unwrap(),
        "# lock"
    );
    assert_eq!(
        std::fs::read_to_string(out.path().join("lib.rs")).unwrap(),
        ""
    );
    lay(root.path(), out.path(), &[target("a", "fn a2() {}")]).unwrap();
    assert_eq!(std::fs::read_to_string(&a).unwrap(), "fn a2() {}");
}

#[test]
fn refuses_to_lay_the_crate_at_a_relative_directory() {
    use super::super::cargo::lay;
    let root = crate::scratch::dir();
    let refused = lay(
        root.path(),
        std::path::Path::new("no-such-relative-crate-dir"),
        &[],
    )
    .unwrap_err();
    assert!(refused.to_string().contains("not absolute"), "{refused}");
    assert!(!std::path::Path::new("no-such-relative-crate-dir").exists());
}

/// A directory left among the scratch crate's test files is cleared like a stale file, not a run's failure.
#[test]
fn a_stale_directory_among_the_test_files_is_removed() {
    use super::super::cargo::{CRATE, lay};
    use crate::scratch::{dir, put};
    let (root, out) = (dir(), dir());
    put(root.path(), &format!("{CRATE}/Cargo.toml"), "[package]");
    put(root.path(), &format!("{CRATE}/Cargo.lock"), "# lock");
    put(out.path(), "tests/leftover/x.rs", "");
    lay(root.path(), out.path(), &[]).unwrap();
    assert!(!out.path().join("tests/leftover").exists());
}

#[test]
fn the_scratch_directory_is_the_checkouts_own() {
    let root = std::path::Path::new("/r");
    assert_eq!(
        super::super::cargo::scratch(root),
        root.join("cli/target/skill-examples")
    );
}
