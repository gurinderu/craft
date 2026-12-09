//! A name missing from a crate the example crate links is the example's error, not a fragment's gap.

use std::collections::BTreeSet;

use super::super::cargo::roots;
use super::super::classify::{Kind, kind};
use super::super::diags::Diag;
use super::super::shape::shape;

fn linked() -> BTreeSet<String> {
    ["std", "tokio", "serde_json"].map(str::to_owned).into()
}

/// The kind of an error at the block's one line `body`.
fn at_line(code: &str, message: &str, body: &str) -> Kind {
    let shaped = shape("x", &super::lines(body));
    let d = Diag {
        code: Some(code.to_owned()),
        message: message.to_owned(),
        line: Some(shaped.map.iter().rposition(|m| *m == Some(0)).unwrap()),
        column: None,
        trait_scope: false,
    };
    kind(&d, &shaped, &linked())
}

#[test]
fn a_name_the_message_places_in_a_linked_crate_is_suspect() {
    let body = "let x = serde_json::no_such_fn(1);";
    let crate_fn = "cannot find function `no_such_fn` in crate `serde_json`";
    assert_eq!(at_line("E0425", crate_fn, body), Kind::Suspect);
    let import = "unresolved import `std::collections::NoSuchMap`";
    assert_eq!(
        at_line("E0432", import, "use std::collections::NoSuchMap;"),
        Kind::Suspect
    );
    assert_eq!(
        at_line(
            "E0433",
            "cannot find `no_such` in `tokio`",
            "tokio::no_such!();"
        ),
        Kind::Suspect
    );
}

#[test]
fn a_name_missing_from_a_linked_crates_module_is_suspect_by_the_path_the_line_spells() {
    let message = "cannot find `NoSuch` in `sync`";
    assert_eq!(
        at_line("E0433", message, "let n = tokio::sync::NoSuch::new();"),
        Kind::Suspect
    );
    assert_eq!(
        at_line("E0433", message, "let n = mine::sync::NoSuch::new();"),
        Kind::Name
    );
}

#[test]
fn a_name_missing_from_the_blocks_own_or_an_unlinked_module_stays_a_fragment() {
    assert_eq!(
        at_line(
            "E0425",
            "cannot find value `cfg` in this scope",
            "let p = cfg.port;"
        ),
        Kind::Name
    );
    let local = "unresolved import `domain::Order`";
    assert_eq!(at_line("E0432", local, "use domain::Order;"), Kind::Name);
    let unlinked = "cannot find function `query` in crate `sqlx`";
    assert_eq!(at_line("E0425", unlinked, "sqlx::query(q);"), Kind::Name);
}

#[test]
fn the_linked_crates_are_the_manifests_dependencies_and_the_standard_library() {
    let manifest = "[package]\nname = \"x\"\n\n[dependencies]\nanyhow = \"1\"\n# note = \"no\"\ntokio-util = { version = \"0.7\" }\n\n[dev-dependencies]\nother = \"1\"\n";
    let got: Vec<String> = roots(manifest).into_iter().collect();
    assert_eq!(got, ["alloc", "anyhow", "core", "std", "tokio_util"]);
}

#[test]
fn every_path_an_unresolved_imports_message_lists_is_read() {
    let message = "unresolved imports `domain::Order`, `std::collections::NoSuchMap`";
    assert_eq!(
        at_line(
            "E0432",
            message,
            "use {domain::Order, std::collections::NoSuchMap};"
        ),
        Kind::Suspect
    );
    let local = "unresolved imports `domain::Order`, `domain::Item`";
    assert_eq!(
        at_line("E0432", local, "use domain::{Order, Item};"),
        Kind::Name
    );
}
