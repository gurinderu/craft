//! The ways the check fails before or around cargo.

use super::super::super::baseline::FILE;
use super::super::super::cargo::{CRATE, scratch};
use super::super::super::{NAME, run};
use super::{SUSPECT, check, checkout};
use crate::cli::{FAILED, USAGE};
use crate::scratch::{put, run as ran};

#[test]
fn an_unreadable_baseline_fails_before_cargo_runs() {
    let root = checkout("{");
    let got = check(root.path());
    assert_eq!(got.code, FAILED);
    assert!(got.err.starts_with(&format!("FAIL  {FILE}")), "{}", got.err);
    assert!(!scratch(root.path()).exists());
}

#[test]
fn a_crate_cargo_cannot_build_fails_the_check() {
    let root = checkout(SUSPECT);
    put(root.path(), &format!("{CRATE}/Cargo.lock"), "version = 4\n");
    let got = check(root.path());
    assert_eq!(got.code, FAILED);
    assert!(
        got.err.contains("cargo check could not check the examples"),
        "{}",
        got.err
    );
    assert!(
        got.err.contains("--locked"),
        "cargo's own words are told: {}",
        got.err
    );
    assert!(
        !got.err.contains("no longer occurs"),
        "the baseline is spared: {}",
        got.err
    );
}

#[test]
fn takes_no_arguments() {
    let root = checkout(SUSPECT);
    let got = ran(run, root.path(), &["x"]);
    assert_eq!(got.code, USAGE);
    assert!(got.err.starts_with(&format!("{NAME}: takes no arguments")));
}

#[test]
fn a_checkout_with_no_skills_directory_fails_saying_so() {
    let root = checkout(SUSPECT);
    std::fs::remove_dir_all(root.path().join("skills")).unwrap();
    let got = check(root.path());
    assert_eq!(got.code, FAILED);
    assert!(
        got.err.starts_with("FAIL  skills/ cannot be read"),
        "{}",
        got.err
    );
}

#[test]
fn a_crate_that_cannot_be_laid_fails_saying_so() {
    let root = checkout(SUSPECT);
    std::fs::remove_file(root.path().join(format!("{CRATE}/Cargo.lock"))).unwrap();
    let got = check(root.path());
    assert_eq!(got.code, FAILED);
    assert!(
        got.err
            .starts_with("FAIL  cargo check could not run over the examples"),
        "{}",
        got.err
    );
    assert!(
        got.err.contains("Cargo.lock"),
        "the path is named: {}",
        got.err
    );
}

#[test]
fn an_unreadable_markdown_file_is_named() {
    let root = checkout(SUSPECT);
    std::fs::write(root.path().join("skills/a/bad.md"), [0xff, 0xfe]).unwrap();
    let got = check(root.path());
    assert_eq!(got.code, FAILED);
    assert!(got.err.contains("skills/a/bad.md"), "{}", got.err);
}
