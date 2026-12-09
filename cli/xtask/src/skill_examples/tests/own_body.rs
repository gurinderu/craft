//! A `?` in the block's own closure, async block or nested function answers to that body, not to the wrapper.

use std::collections::BTreeSet;

use super::super::classify::{Kind, kind};
use super::super::diags::Diag;
use super::classify::d;

/// A closure of the block's own, returning `anyhow::Result` itself, says what the wrapper would: it stays the
/// example's because its lines are the closure's.
#[test]
fn a_conversion_inside_the_blocks_own_closure_is_the_examples() {
    use super::super::shape::shape;
    let body = super::lines(
        "let c = || -> anyhow::Result<u8> {\n    let r: Result<u8, String> = Ok(1);\n    Ok(r?)\n};\nlet s: Result<u8, String> = Ok(2);\nlet t = s?;",
    );
    let shaped = shape("x", &body);
    assert!(
        shaped.hoisted && shaped.nested == [((0, 8), (3, 1))],
        "{:?}",
        shaped.nested
    );
    let q = "`?` couldn't convert the error: `String: std::error::Error` is not satisfied";
    let at = |block_line: usize| {
        shaped
            .map
            .iter()
            .rposition(|m| *m == Some(block_line))
            .unwrap()
    };
    assert_eq!(
        kind(&d(Some("E0277"), q, at(2)), &shaped, &BTreeSet::new()),
        Kind::Suspect
    );
    assert_eq!(
        kind(&d(Some("E0277"), q, at(5)), &shaped, &BTreeSet::new()),
        Kind::Artifact
    );
}

/// An async block's and a nested function's lines are the block's own bodies too, so their `?` stays the example's.
#[test]
fn an_async_blocks_and_a_nested_functions_lines_are_the_blocks_own() {
    use super::super::shape::shape;
    let body = super::lines(
        "let a = async {\n    f()?\n};\nlet g = {\n    fn inner() -> u8 {\n        h()?\n    }\n};\nlet t = s?;",
    );
    let shaped = shape("x", &body);
    assert_eq!(
        shaped.nested,
        [((0, 8), (2, 1)), ((4, 4), (6, 5))],
        "{:?}",
        shaped.nested
    );
    let q = "`?` couldn't convert the error: `String: std::error::Error` is not satisfied";
    let at = |block_line: usize| {
        shaped
            .map
            .iter()
            .rposition(|m| *m == Some(block_line))
            .unwrap()
    };
    for own in [1, 5] {
        assert_eq!(
            kind(&d(Some("E0277"), q, at(own)), &shaped, &BTreeSet::new()),
            Kind::Suspect,
            "{own}"
        );
    }
    assert_eq!(
        kind(&d(Some("E0277"), q, at(8)), &shaped, &BTreeSet::new()),
        Kind::Artifact
    );
}

/// The wrapper's `?` after a closure on its line — `.ok_or_else(|| ..)?` — is still the wrapper's; one inside the
/// closure on that line is the closure's. Without a column the whole line counts as the closure's.
#[test]
fn a_question_mark_after_a_closure_on_its_line_is_the_wrappers() {
    use super::super::shape::shape;
    let shaped = shape("x", &super::lines("let v = o.ok_or_else(|| e(g()?))?;"));
    let line = shaped.map.iter().rposition(|m| *m == Some(0)).unwrap();
    let q = "the `?` operator can only be used on `Result`s, not `Option`s, in an async function that returns `Result`";
    let at = |column: Option<usize>| Diag {
        column,
        ..d(Some("E0277"), q, line)
    };
    assert_eq!(
        kind(&at(Some(32)), &shaped, &BTreeSet::new()),
        Kind::Artifact
    );
    // The closure's end is past it: column 31, the `)` after it, is already outside.
    assert_eq!(
        kind(&at(Some(31)), &shaped, &BTreeSet::new()),
        Kind::Artifact
    );
    assert_eq!(
        kind(&at(Some(29)), &shaped, &BTreeSet::new()),
        Kind::Suspect
    );
    assert_eq!(kind(&at(None), &shaped, &BTreeSet::new()), Kind::Suspect);
}
