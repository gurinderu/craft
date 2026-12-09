use super::super::classify::{Kind, kind};
use super::super::diags::Diag;
use super::super::shape::Shaped;

/// A target of five lines: 0 the header, 1 an item line, 2 the wrapper, 3 a statement line, 4 the wrapper's close.
fn shaped(elided_impls: Vec<usize>) -> Shaped {
    Shaped {
        text: String::new(),
        map: vec![None, Some(0), None, Some(1), None],
        elided_impls,
        wrap: Some(2),
        hoisted: true,
    }
}

fn d(code: Option<&str>, message: &str, line: usize) -> Diag {
    Diag {
        code: code.map(str::to_owned),
        message: message.to_owned(),
        line: Some(line),
        trait_scope: false,
    }
}

fn k(code: Option<&str>, message: &str, line: usize) -> Kind {
    kind(&d(code, message, line), &shaped(vec![]))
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
    assert_eq!(kind(&missing_use, &shaped(vec![])), Kind::Name);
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
    assert_eq!(k(None, "expected item", 0), Kind::Artifact);
    let unplaced = Diag {
        line: None,
        ..d(Some("E0308"), "mismatched types", 0)
    };
    assert_eq!(kind(&unplaced, &shaped(vec![])), Kind::Artifact);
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

#[test]
fn missing_trait_items_are_the_extractions_only_under_an_elided_impl() {
    let missing = d(Some("E0046"), "not all trait items implemented", 1);
    assert_eq!(kind(&missing, &shaped(vec![0])), Kind::Artifact);
    assert_eq!(kind(&missing, &shaped(vec![])), Kind::Suspect);
    // An elided impl on another line excuses nothing here.
    assert_eq!(kind(&missing, &shaped(vec![1])), Kind::Suspect);
}

#[test]
fn lints_and_the_closing_summary_are_not_compile_errors() {
    assert_eq!(
        k(Some("unused_variables"), "unused variable", 1),
        Kind::Ignored
    );
    assert_eq!(
        k(None, "aborting due to 2 previous errors", 0),
        Kind::Ignored
    );
    assert_eq!(k(None, "expected one of `;`", 1), Kind::Suspect);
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
    assert_eq!(kind(&d(Some("E0277"), q, 2), &shaped), Kind::Suspect);
    let hoisted = shape("x", &super::lines("let v: Option<u8> = None;\nlet w = v?;"));
    assert!(hoisted.hoisted);
    assert_eq!(kind(&d(Some("E0277"), q, 5), &hoisted), Kind::Artifact);
}
