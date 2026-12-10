//! A macro's arguments are tokens to tree-sitter: the closures and async blocks among them are the block's own
//! bodies all the same, and a `?` there stays the example's.

use std::collections::BTreeSet;

use super::super::classify::{Kind, kind};
use super::super::diags::Diag;
use super::super::shape::{Shaped, shape};
use super::classify::d;

const CONVERT: &str =
    "`?` couldn't convert the error: `String: std::error::Error` is not satisfied";

/// The kind of a conversion error at block line `line`, column `column`.
fn at(shaped: &Shaped, line: usize, column: usize) -> Kind {
    let target = shaped.map.iter().rposition(|m| *m == Some(line)).unwrap();
    let diag = Diag {
        column: Some(column),
        ..d(Some("E0277"), CONVERT, target)
    };
    kind(&diag, shaped, &BTreeSet::new())
}

/// An async block among a macro's arguments and a closure in `vec![..]` are read again as Rust, at their own
/// columns; a `?` on a macro's argument outside any body is still the wrapper's.
#[test]
fn a_closure_or_async_block_among_a_macros_arguments_is_the_blocks_own() {
    let shaped = shape(
        "x",
        &super::lines(
            "let r = tokio::try_join!(async {\n    s?;\n    Ok::<_, anyhow::Error>(1)\n}, g());\nlet v = vec![|| -> anyhow::Result<u8> { Ok(t?) }];\nprintln!(\"{}\", u?);",
        ),
    );
    assert!(shaped.hoisted);
    assert!(
        shaped.nested.contains(&((0, 25), (3, 1))) && shaped.nested.contains(&((4, 13), (4, 48))),
        "{:?}",
        shaped.nested
    );
    assert_eq!(at(&shaped, 1, 5), Kind::Suspect);
    assert_eq!(at(&shaped, 4, 44), Kind::Suspect);
    assert_eq!(at(&shaped, 5, 16), Kind::Artifact);
}

/// A macro inside a macro's arguments is read in turn.
#[test]
fn a_body_in_a_macro_inside_a_macro_is_the_blocks_own() {
    let shaped = shape(
        "x",
        &super::lines("assert!(matches!(f(async { s? }), Ok(1)));\nlet t = w?;"),
    );
    assert!(
        shaped.nested.contains(&((0, 19), (0, 31))),
        "{:?}",
        shaped.nested
    );
    assert_eq!(at(&shaped, 0, 28), Kind::Suspect);
    assert_eq!(at(&shaped, 1, 9), Kind::Artifact);
}

/// A macro whose arguments no reading takes as Rust — `select!`'s arms — counts whole as a body of its own: its `?`
/// is not excused as the wrapper's.
#[test]
fn a_macro_whose_arguments_are_not_rust_counts_whole() {
    let shaped = shape(
        "x",
        &super::lines("tokio::select! {\n    v = rx => { w?; }\n}\nlet t = s?;"),
    );
    assert_eq!(at(&shaped, 1, 17), Kind::Suspect);
    assert_eq!(at(&shaped, 3, 9), Kind::Artifact);
}
