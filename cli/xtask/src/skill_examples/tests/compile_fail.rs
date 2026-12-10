//! What a `rust,compile_fail` block must do to pass: fail for real, with a code it names.

use super::super::judge::judge;
use super::super::skip::Expect;
use super::judge::{checked, err, sent};

#[test]
fn compile_fail_passes_only_on_a_real_error_of_a_named_code() {
    let fails = |codes: &[&str]| Expect::Fails(codes.iter().map(|c| (*c).to_owned()).collect());
    let real = checked(&[("a", err("E0382", "use of moved value"))], &[]);
    assert_eq!(judge(&[sent("a", fails(&["E0382"]))], &real).passed, 1);
    assert_eq!(judge(&[sent("a", fails(&[]))], &real).passed, 1);
    let wrong = judge(&[sent("a", fails(&["E0499"]))], &real);
    assert!(
        wrong.problems[0].contains("did not fail for real with E0499"),
        "{:?}",
        wrong.problems
    );
    let names = checked(&[("a", err("E0425", "cannot find value `x`"))], &[]);
    assert_eq!(judge(&[sent("a", fails(&[]))], &names).problems.len(), 1);
    let compiled = judge(&[sent("a", fails(&[]))], &checked(&[], &["a"]));
    assert!(compiled.problems[0].starts_with("skills/a.md:10: rust,compile_fail"));
    assert_eq!(compiled.passed, 0);
    assert!(compiled.failed.is_empty());
}

/// The extraction's own errors are no failure a `compile_fail` block can claim; "type annotations needed" is.
#[test]
fn compile_fail_refuses_the_extractions_errors_and_takes_an_annotation_error() {
    let fails = Expect::Fails(Vec::new());
    let twice = checked(
        &[("a", err("E0428", "the name `f` is defined multiple times"))],
        &[],
    );
    let refused = judge(&[sent("a", fails.clone())], &twice);
    assert!(
        refused.problems[0].contains("did not fail for real"),
        "{:?}",
        refused.problems
    );
    let annotation = checked(&[("a", err("E0282", "type annotations needed"))], &[]);
    assert_eq!(judge(&[sent("a", fails)], &annotation).passed, 1);
}
