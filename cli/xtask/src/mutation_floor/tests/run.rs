//! The command (realm @nick/craft, #172): what CI's `test` job reads is the exit code and the lines, so they are
//! pinned here, not only the problems.

use std::fs;

use super::super::floor::FILE;
use super::super::run;
use super::MUTATE;
use super::repo::{floor_text, scored};
use crate::cli::{FAILED, PASSED, USAGE};
use crate::scratch::{put, run as check};

#[test]
fn a_floor_that_holds_against_base_exits_0_and_names_the_base() {
    let (root, base) = scored(Some(70.0), 70.0);
    let r = check(run, root.path(), &["--base", &base]);
    assert_eq!(
        (r.code, r.out, r.err),
        (
            PASSED,
            format!(
                "check-mutation-floor: neither the floor nor what it is measured over falls against {base}\n"
            ),
            String::new()
        )
    );
}

#[test]
fn without_base_it_says_nothing_was_compared() {
    let (root, _) = scored(Some(70.0), 70.0);
    let r = check(run, root.path(), &[]);
    assert_eq!(
        (r.code, r.out.as_str(), r.err.as_str()),
        (
            PASSED,
            "check-mutation-floor: integrations/shared/config/stryker.config.mjs applies the well-formed floor file (no --base given, nothing compared)\n",
            ""
        )
    );
}

#[test]
fn a_base_that_is_no_commit_or_no_ref_after_base_exits_1_naming_it() {
    let (root, _) = scored(Some(70.0), 70.0);
    let bad = check(run, root.path(), &["--base", "no-such-ref"]);
    assert_eq!(
        (bad.code, bad.out.as_str(), bad.err.as_str()),
        (
            FAILED,
            "",
            "FAIL the base no-such-ref is not a commit in this repository — fetch it first\n"
        )
    );
    let empty = check(run, root.path(), &["--base"]);
    assert_eq!(
        (empty.code, empty.err.as_str()),
        (
            FAILED,
            "FAIL the base  is not a commit in this repository — fetch it first\n"
        )
    );
}

#[test]
fn other_arguments_are_a_usage_error() {
    let (root, base) = scored(Some(70.0), 70.0);
    for args in [
        vec!["--since", "x"],
        vec!["--base", &base, "x"],
        vec![&base],
    ] {
        let r = check(run, root.path(), &args);
        assert_eq!((r.code, r.out.as_str()), (USAGE, ""), "{args:?}");
        assert!(
            r.err
                .starts_with("check-mutation-floor: unknown arguments "),
            "{}",
            r.err
        );
    }
}

#[test]
fn a_missing_floor_file_exits_1_naming_the_file() {
    let (root, _) = scored(Some(70.0), 70.0);
    fs::remove_file(root.path().join(FILE)).unwrap();
    let r = check(run, root.path(), &[]);
    assert_eq!((r.code, r.out.as_str()), (FAILED, ""));
    assert_eq!(r.err.lines().count(), 1);
    assert!(
        r.err
            .starts_with("FAIL integrations/shared/mutation-floor.json: "),
        "{}",
        r.err
    );
}

#[test]
fn a_malformed_floor_file_exits_1_with_the_form_it_must_have() {
    let (root, _) = scored(Some(70.0), 70.0);
    put(root.path(), FILE, r#"{ "break": 70, "mutate": [""] }"#);
    let r = check(run, root.path(), &[]);
    assert_eq!((r.code, r.out.as_str()), (FAILED, ""));
    assert_eq!(r.err.lines().count(), 1);
    assert!(
        r.err
            .starts_with("FAIL integrations/shared/mutation-floor.json must be "),
        "{}",
        r.err
    );
}

#[test]
fn a_malformed_floor_file_on_the_base_fails_saying_it_is_the_base_s() {
    let (root, base) = super::repo::repo(
        &[
            (FILE, r#"{ "break": 70 }"#),
            (super::super::config::CONFIG, super::repo::DERIVED),
        ],
        &[(FILE, &floor_text(70.0, &MUTATE))],
    );
    let r = check(run, root.path(), &["--base", &base]);
    assert_eq!(r.code, FAILED);
    assert_eq!(r.err.lines().count(), 1);
    assert!(
        r.err.starts_with(&format!(
            "FAIL on the base {base}: integrations/shared/mutation-floor.json must be "
        )),
        "{}",
        r.err
    );
}

#[test]
fn a_lowered_floor_exits_1_with_the_problem_on_stderr_nothing_on_stdout() {
    let (root, base) = scored(Some(75.0), 70.0);
    let r = check(run, root.path(), &["--base", &base]);
    assert_eq!((r.code, r.out.as_str()), (FAILED, ""));
    assert!(
        r.err.starts_with("FAIL ") && r.err.contains("from 75 to 70"),
        "{}",
        r.err
    );
}
