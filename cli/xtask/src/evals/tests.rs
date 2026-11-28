use std::collections::BTreeSet;
use std::fs;

use serde_json::{Value, json};

use super::{known_skills, lint_case, lint_corpus, run};
use crate::cli::{FAILED, PASSED, USAGE};
use crate::scratch::{dir, put, run as check};

fn known() -> BTreeSet<String> {
    ["rust-review", "debugging", "nix-review"]
        .map(str::to_owned)
        .into()
}

fn ok() -> Value {
    json!({ "skills": ["rust-review"], "query": "review this diff", "expected_behavior": ["selects rust-review"] })
}

/// `ok()` with `key` set to `value`.
fn with(key: &str, value: Value) -> Value {
    let mut case = ok();
    case[key] = value;
    case
}

fn lint(case: &Value) -> Vec<String> {
    lint_case(case, &known(), 0)
}

#[test]
fn a_well_formed_case_is_clean() {
    assert!(lint(&ok()).is_empty());
}

#[test]
fn an_unknown_skill_id_is_named() {
    assert_eq!(
        lint(&with("skills", json!(["ghost-skill"]))),
        ["case[0] references unknown skill \"ghost-skill\""]
    );
}

#[test]
fn skills_must_be_a_non_empty_array() {
    for skills in [json!([]), json!("rust-review"), Value::Null] {
        assert_eq!(
            lint(&with("skills", skills)),
            ["case[0] skills must be a non-empty array"]
        );
    }
    assert_eq!(
        lint(&json!({ "query": "q", "expected_behavior": ["x"] })),
        ["case[0] skills must be a non-empty array"]
    );
}

#[test]
fn each_problem_of_a_case_is_reported_in_order() {
    assert_eq!(
        lint_case(
            &with("skills", json!(["", 7, "ghost", "rust-review"])),
            &known(),
            3
        ),
        [
            "case[3] skills has a non-string/empty entry",
            "case[3] skills has a non-string/empty entry",
            "case[3] references unknown skill \"ghost\""
        ]
    );
    assert_eq!(
        lint(&json!({ "skills": [], "query": "", "expected_behavior": [1] })),
        [
            "case[0] skills must be a non-empty array",
            "case[0] query must be a non-empty string",
            "case[0] expected_behavior has a non-string/empty assertion"
        ]
    );
}

#[test]
fn the_query_must_be_a_non_empty_string() {
    for query in [json!("   "), json!(42), json!("\u{FEFF}")] {
        assert_eq!(
            lint(&with("query", query)),
            ["case[0] query must be a non-empty string"]
        );
    }
}

#[test]
fn expected_behavior_must_be_non_empty_string_assertions() {
    assert_eq!(
        lint(&with("expected_behavior", json!([]))),
        ["case[0] expected_behavior must be a non-empty array"]
    );
    assert_eq!(
        lint(&with("expected_behavior", json!("x"))),
        ["case[0] expected_behavior must be a non-empty array"]
    );
    for assertions in [json!(["ok", ""]), json!(["  "]), json!(["ok", null])] {
        assert_eq!(
            lint(&with("expected_behavior", assertions)),
            ["case[0] expected_behavior has a non-string/empty assertion"]
        );
    }
}

#[test]
fn a_case_that_is_no_object_is_refused() {
    for case in [Value::Null, json!(["x"]), json!(5), json!("x")] {
        assert_eq!(lint(&case), ["case[0] is not an object"]);
    }
    assert_eq!(
        lint(&with("skills", json!(["  "]))),
        ["case[0] skills has a non-string/empty entry"]
    );
}

#[test]
fn the_corpus_is_a_non_empty_array() {
    assert_eq!(
        lint_corpus(&json!({}), &known()),
        ["corpus root must be a JSON array"]
    );
    assert_eq!(lint_corpus(&json!([]), &known()), ["corpus is empty"]);
}

#[test]
fn a_repeated_query_is_flagged_trimmed_and_blank_ones_are_not_repeats() {
    assert_eq!(
        lint_corpus(&json!([ok(), ok()]), &known()),
        ["case[1] duplicate query (also case[0])"]
    );
    let padded = with("query", json!("  review this diff "));
    assert_eq!(
        lint_corpus(&json!([ok(), padded, ok()]), &known()),
        [
            "case[1] duplicate query (also case[0])",
            "case[2] duplicate query (also case[0])"
        ]
    );
    let blank = with("query", json!(""));
    assert_eq!(
        lint_corpus(&json!([blank.clone(), blank]), &known()),
        [
            "case[0] query must be a non-empty string",
            "case[1] query must be a non-empty string"
        ]
    );
}

#[test]
fn per_case_problems_carry_their_index_and_a_bad_case_is_reported_not_thrown_on() {
    let ghost = with("skills", json!(["ghost"]));
    assert_eq!(
        lint_corpus(&json!([ok(), ghost]), &known()),
        [
            "case[1] references unknown skill \"ghost\"",
            "case[1] duplicate query (also case[0])"
        ]
    );
    assert_eq!(
        lint_corpus(&json!([null]), &known()),
        ["case[0] is not an object"]
    );
    let numeric = with("query", json!(42));
    assert_eq!(
        lint_corpus(&json!([numeric.clone(), numeric]), &known()),
        [
            "case[0] query must be a non-empty string",
            "case[1] query must be a non-empty string"
        ]
    );
}

#[test]
fn known_skills_are_the_entries_holding_a_skill_md() {
    let d = dir();
    put(d.path(), "real/SKILL.md", "---\n---\n");
    fs::create_dir(d.path().join("empty")).unwrap();
    put(d.path(), "stray.md", "");
    assert_eq!(
        known_skills(d.path()).unwrap(),
        BTreeSet::from(["real".to_owned()])
    );
}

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
