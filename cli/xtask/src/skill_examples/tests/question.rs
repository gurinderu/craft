//! When a `?` error is the wrapper's, and when it stays the example's.

use std::collections::BTreeSet;

use super::super::classify::{Kind, kind};
use super::classify::{d, k};

#[test]
fn question_mark_is_the_wrappers_only_inside_it() {
    let q = "the `?` operator can only be used on `Result`s, not `Option`s, in an async function that returns `Result`";
    assert_eq!(k(Some("E0277"), q, 3), Kind::Artifact);
    assert_eq!(
        k(
            Some("E0277"),
            "`?` couldn't convert the error: `String: std::error::Error` is not satisfied",
            3
        ),
        Kind::Artifact
    );
    assert_eq!(k(Some("E0277"), q, 1), Kind::Suspect);
    assert_eq!(
        k(Some("E0277"), "`User` doesn't implement `Debug`", 3),
        Kind::Suspect
    );
}

/// The wrapper's own `?` says it stands in an async function returning `Result`, or that `anyhow::Error` cannot take
/// the error; a closure's or an async block's `?` inside the statements is the example's.
#[test]
fn question_mark_in_a_closure_or_async_block_inside_the_wrapper_is_the_examples() {
    let closure =
        "the `?` operator can only be used in a closure that returns `Result` or `Option`";
    assert_eq!(k(Some("E0277"), closure, 3), Kind::Suspect);
    let block =
        "the `?` operator can only be used in an async block that returns `Result` or `Option`";
    assert_eq!(k(Some("E0277"), block, 3), Kind::Suspect);
}

/// A block that went into the wrapper whole (a line holds an item and a statement) may hold its own async function,
/// whose `?` on an `Option` reads as the wrapper's: there it stays the example's.
#[test]
fn question_mark_in_a_block_wrapped_whole_is_the_examples() {
    use super::super::shape::shape;
    let body = super::lines(
        "async fn f() -> anyhow::Result<u8> { let v: Option<u8> = None; Ok(v?) } let x = 1;",
    );
    let shaped = shape("x", &body);
    assert!(!shaped.hoisted && shaped.wrap == Some(1));
    let q = "the `?` operator can only be used on `Result`s, not `Option`s, in an async function that returns `Result`";
    assert_eq!(
        kind(&d(Some("E0277"), q, 2), &shaped, &BTreeSet::new()),
        Kind::Suspect
    );
    let hoisted = shape("x", &super::lines("let v: Option<u8> = None;\nlet w = v?;"));
    assert!(hoisted.hoisted);
    assert_eq!(
        kind(&d(Some("E0277"), q, 5), &hoisted, &BTreeSet::new()),
        Kind::Artifact
    );
}

/// rustc 1.99's words for a closure's or an async block's own conversion, read off its output.
#[test]
fn a_conversion_to_a_closures_own_error_type_is_the_examples() {
    assert_eq!(
        k(
            Some("E0277"),
            "`?` couldn't convert the error to `MyErr`",
            3
        ),
        Kind::Suspect
    );
    assert_eq!(
        k(
            Some("E0277"),
            "`?` couldn't convert the error to `std::io::Error`",
            3
        ),
        Kind::Suspect
    );
}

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
        shaped.hoisted && shaped.nested == [0, 1, 2, 3],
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
    assert_eq!(shaped.nested, [0, 1, 2, 4, 5, 6], "{:?}", shaped.nested);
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
