use std::collections::BTreeSet;

use super::super::classify::{Kind, kind};
use super::super::diags::Diag;
use super::super::shape::Shaped;

/// A target of five lines: 0 the header, 1 an item line, 2 the wrapper, 3 a statement line, 4 the wrapper's close.
pub fn shaped(elided_impls: Vec<usize>) -> Shaped {
    Shaped {
        text: String::new(),
        map: vec![None, Some(0), None, Some(1), None],
        elided_impls,
        wrap: Some(2),
        hoisted: true,
        nested: vec![],
    }
}

pub fn d(code: Option<&str>, message: &str, line: usize) -> Diag {
    Diag {
        code: code.map(str::to_owned),
        message: message.to_owned(),
        line: Some(line),
        column: None,
        trait_scope: false,
    }
}

pub fn k(code: Option<&str>, message: &str, line: usize) -> Kind {
    kind(&d(code, message, line), &shaped(vec![]), &BTreeSet::new())
}

#[test]
fn names_it_cannot_resolve_are_a_fragments() {
    assert_eq!(k(Some("E0425"), "cannot find value `x`", 3), Kind::Name);
    assert_eq!(k(Some("E0433"), "failed to resolve", 1), Kind::Name);
    assert_eq!(
        k(Some("E0423"), "cannot find value `cfg` in this scope", 3),
        Kind::Name
    );
    assert_eq!(
        k(None, "cannot find derive macro `Parser` in this scope", 1),
        Kind::Name
    );
    assert_eq!(
        k(Some("E0423"), "expected value, found struct `A`", 3),
        Kind::Suspect
    );
}

#[test]
fn a_method_error_is_a_names_only_when_it_says_so() {
    let mut missing_use = d(Some("E0599"), "no method named `read_to_string`", 3);
    missing_use.trait_scope = true;
    assert_eq!(
        kind(&missing_use, &shaped(vec![]), &BTreeSet::new()),
        Kind::Name
    );
    let on_never = "no method named `run` found for type `!` in the current scope";
    assert_eq!(k(Some("E0599"), on_never, 3), Kind::Name);
    assert_eq!(
        k(
            Some("E0599"),
            "no method named `x` found for struct `A` in the current scope",
            3
        ),
        Kind::Suspect
    );
}

#[test]
fn type_annotations_needed_is_its_own_kind() {
    assert_eq!(
        k(Some("E0282"), "type annotations needed", 3),
        Kind::Annotation
    );
}

#[test]
fn what_the_extraction_made_is_its_artifact() {
    assert_eq!(k(Some("E0308"), "mismatched types", 4), Kind::Artifact);
    assert_eq!(
        k(None, "this file contains an unclosed delimiter", 4),
        Kind::Suspect
    );
    let unplaced = Diag {
        line: None,
        ..d(Some("E0308"), "mismatched types", 0)
    };
    assert_eq!(
        kind(&unplaced, &shaped(vec![]), &BTreeSet::new()),
        Kind::Artifact
    );
    assert_eq!(
        k(Some("E0428"), "the name `f` is defined multiple times", 1),
        Kind::Artifact
    );
    assert_eq!(
        k(Some("E0583"), "file not found for module `common`", 1),
        Kind::Artifact
    );
    assert_eq!(
        k(
            None,
            "`self` parameter is only allowed in associated functions",
            1
        ),
        Kind::Artifact
    );
    assert_eq!(k(None, "free function without a body", 1), Kind::Artifact);
}

#[test]
fn missing_trait_items_are_the_extractions_only_under_an_elided_impl() {
    let missing = d(Some("E0046"), "not all trait items implemented", 1);
    assert_eq!(
        kind(&missing, &shaped(vec![0]), &BTreeSet::new()),
        Kind::Artifact
    );
    assert_eq!(
        kind(&missing, &shaped(vec![]), &BTreeSet::new()),
        Kind::Suspect
    );
    // An elided impl on another line excuses nothing here.
    assert_eq!(
        kind(&missing, &shaped(vec![1]), &BTreeSet::new()),
        Kind::Suspect
    );
}

#[test]
fn a_lint_at_error_level_fails_and_the_closing_summary_does_not() {
    let overflow = "literal out of range for `u8`";
    assert_eq!(k(Some("overflowing_literals"), overflow, 1), Kind::Suspect);
    assert_eq!(
        k(None, "aborting due to 2 previous errors", 0),
        Kind::Ignored
    );
    assert_eq!(k(None, "expected one of `;`", 1), Kind::Suspect);
}
