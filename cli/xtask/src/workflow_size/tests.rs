use std::path::Path;

use super::{CEILING, HARNESS_LIMIT, run, size_problems};
use crate::cli::{FAILED, PASSED, USAGE};
use crate::scratch::{dir, put, run as check};

#[test]
fn the_ceiling_sits_below_the_harness_limit() {
    assert_eq!(HARNESS_LIMIT, 524_288);
    assert_eq!(CEILING, 512_000);
}

#[test]
fn at_the_ceiling_passes_one_byte_over_fails_naming_the_file_its_size_and_the_harness_limit() {
    assert!(size_problems(&[("a.js".to_owned(), CEILING)], CEILING).is_empty());
    assert_eq!(
        size_problems(
            &[("a.js".to_owned(), 10), ("b.js".to_owned(), CEILING + 1)],
            CEILING
        ),
        [
            "integrations/claude-code/workflows/b.js is 512001 bytes, over the 512000-byte ceiling (the harness does not register a workflow script over 524288 bytes)"
        ]
    );
}

/// A checkout whose workflows directory holds each `(name, bytes)`.
fn checkout(files: &[(&str, u64)]) -> tempfile::TempDir {
    let root = dir();
    std::fs::create_dir_all(root.path().join("integrations/claude-code/workflows")).unwrap();
    for (name, bytes) in files {
        let text = "x".repeat(usize::try_from(*bytes).unwrap());
        put(
            root.path(),
            &format!("integrations/claude-code/workflows/{name}"),
            &text,
        );
    }
    root
}

#[test]
fn a_script_over_the_ceiling_fails_and_only_js_is_counted() {
    let big = checkout(&[
        ("b.js", CEILING + 1),
        ("a.js", 3),
        ("notes.md", CEILING + 1),
    ]);
    let r = check(run, big.path(), &[]);
    assert_eq!(r.code, FAILED);
    assert_eq!(
        r.out,
        format!(
            "ok    integrations/claude-code/workflows/a.js 3 bytes ({} under the ceiling)\n",
            CEILING - 3
        )
    );
    assert_eq!(r.err.lines().count(), 1);
    assert!(
        r.err
            .starts_with("FAIL  integrations/claude-code/workflows/b.js is 512001 bytes"),
        "{}",
        r.err
    );
}

#[test]
fn all_fitting_passes_and_none_at_all_fails() {
    assert_eq!(
        check(run, checkout(&[("a.js", CEILING)]).path(), &[]).code,
        PASSED
    );
    let none = check(run, checkout(&[]).path(), &[]);
    assert_eq!(
        (none.code, none.err.as_str()),
        (
            FAILED,
            "FAIL  integrations/claude-code/workflows/ :: no .js scripts found — nothing was checked\n"
        )
    );
    let gone = check(run, Path::new("/nonexistent-craft"), &[]);
    assert_eq!(gone.code, FAILED);
    assert!(
        gone.err
            .starts_with("FAIL  integrations/claude-code/workflows/ :: cannot be read: "),
        "{}",
        gone.err
    );
}

#[test]
fn it_takes_no_arguments() {
    let root = checkout(&[("a.js", 1)]);
    assert_eq!(check(run, root.path(), &["x"]).code, USAGE);
}

#[test]
fn the_shipped_workflows_fit() {
    let r = check(run, &crate::root(), &[]);
    assert_eq!((r.code, r.err.as_str()), (PASSED, ""));
}
