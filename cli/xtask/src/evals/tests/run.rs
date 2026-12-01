//! The command over a scratch checkout: its lines and exit code.

use super::super::run;
use crate::cli::{FAILED, PASSED, USAGE};
use crate::scratch::{dir, put, run as check};

/// A checkout with the one skill `a` and `corpus` as its evals.json.
fn checkout(corpus: &str) -> tempfile::TempDir {
    let root = dir();
    put(root.path(), "skills/a/SKILL.md", "");
    put(root.path(), "evals/evals.json", corpus);
    root
}

const CASE: &str = r#"{ "skills": ["a"], "query": "q", "expected_behavior": ["x"] }"#;

#[test]
fn a_well_formed_corpus_passes_with_its_counts() {
    let r = check(run, checkout(&format!("[{CASE}]")).path(), &[]);
    assert_eq!(
        (r.code, r.out.as_str(), r.err.as_str()),
        (
            PASSED,
            "checked 1 eval case(s) against 1 skills\n\nall clean\n",
            ""
        )
    );
}

#[test]
fn an_unknown_skill_fails_and_unreadable_json_counts_nothing() {
    let r = check(
        run,
        checkout(&format!("[{}]", CASE.replace("[\"a\"]", "[\"nope\"]"))).path(),
        &[],
    );
    assert_eq!(
        (r.code, r.out.as_str(), r.err.as_str()),
        (
            FAILED,
            "checked 1 eval case(s) against 1 skills\n\n1 problem(s)\n",
            "FAIL  evals/evals.json :: case[0] references unknown skill \"nope\"\n"
        )
    );
    let broken = check(run, checkout("{").path(), &[]);
    assert_eq!((broken.code, broken.out.as_str()), (FAILED, ""));
    assert!(
        broken.err.starts_with("FAIL  evals/evals.json :: "),
        "{}",
        broken.err
    );
    let gone = dir();
    let missing = check(run, gone.path(), &[]);
    assert_eq!((missing.code, missing.out.as_str()), (FAILED, ""));
    assert!(
        missing.err.starts_with("FAIL  evals/evals.json :: "),
        "{}",
        missing.err
    );
}

#[test]
fn a_corpus_with_no_skills_directory_fails() {
    let root = dir();
    put(root.path(), "evals/evals.json", &format!("[{CASE}]"));
    let r = check(run, root.path(), &[]);
    assert_eq!((r.code, r.out.as_str()), (FAILED, ""));
    assert!(
        r.err.starts_with("FAIL  skills/ :: cannot be read: "),
        "{}",
        r.err
    );
}

#[test]
fn it_takes_no_arguments() {
    let root = checkout(&format!("[{CASE}]"));
    assert_eq!(check(run, root.path(), &["x"]).code, USAGE);
}

/// What gives the corpus a check without a model: a renamed or removed skill the corpus still names fails here.
#[test]
fn the_shipped_corpus_is_well_formed_and_names_only_real_skills() {
    let r = check(run, &crate::root(), &[]);
    assert_eq!((r.code, r.err.as_str()), (PASSED, ""));
}
