use serde_json::json;

use super::super::diags::{Diag, read};

fn test_target(name: &str) -> serde_json::Value {
    json!({ "name": name, "kind": ["test"] })
}

fn span(file: &str, line: u64, primary: bool) -> serde_json::Value {
    json!({ "file_name": file, "line_start": line, "is_primary": primary, "expansion": null })
}

#[test]
fn reads_errors_clean_targets_and_what_kept_cargo_from_them() {
    let lines = [
        json!({ "reason": "compiler-artifact", "target": test_target("b1") }),
        json!({ "reason": "compiler-artifact", "target": { "name": "serde", "kind": ["lib"] } }),
        json!({ "reason": "compiler-message", "target": test_target("b2"), "message": {
            "level": "error", "code": { "code": "E0425" }, "message": "cannot find value `x`",
            "spans": [span("tests/b2.rs", 9, false), span("tests/b2.rs", 4, true)], "children": [] } }),
        json!({ "reason": "compiler-message", "target": test_target("b2"), "message": {
            "level": "warning", "code": null, "message": "unused", "spans": [], "children": [] } }),
        json!({ "reason": "compiler-message", "target": { "name": "dep", "kind": ["lib"] }, "message": {
            "level": "error", "code": null, "message": "boom", "rendered": "error: boom", "spans": [] } }),
        json!({ "reason": "build-finished", "success": false }),
    ];
    let stdout: String = lines.iter().map(|l| format!("{l}\nnot json\n")).collect();
    let got = read(&stdout);
    assert_eq!(got.clean.iter().collect::<Vec<_>>(), ["b1"]);
    assert_eq!(
        got.errors["b2"],
        [Diag {
            code: Some("E0425".to_owned()),
            message: "cannot find value `x`".to_owned(),
            line: Some(3),
            column: None,
            trait_scope: false,
        }]
    );
    assert_eq!(got.errors.len(), 1);
    assert_eq!(got.broken, ["error: boom"]);
}

#[test]
fn a_span_in_a_macro_is_followed_back_to_the_target_and_a_trait_hint_is_kept() {
    let message = json!({
        "level": "error", "code": { "code": "E0599" }, "message": "no method named `x`",
        "spans": [{ "file_name": "/registry/tokio/macros.rs", "line_start": 70, "is_primary": true,
            "expansion": { "span": { "file_name": "tests/b.rs", "line_start": 12, "column_start": 5, "is_primary": false } } }],
        "children": [{ "message": "items from traits can only be used if the trait is in scope" }],
    });
    let stdout =
        json!({ "reason": "compiler-message", "target": test_target("b"), "message": message })
            .to_string();
    let d = &read(&stdout).errors["b"][0];
    assert_eq!((d.line, d.column), (Some(11), Some(4)));
    assert!(d.trait_scope);
}

#[test]
fn an_error_with_no_span_in_the_target_has_no_line() {
    let message = json!({ "level": "error", "code": null, "message": "aborting due to 2 previous errors",
        "spans": [], "children": [] });
    let stdout =
        json!({ "reason": "compiler-message", "target": test_target("b"), "message": message })
            .to_string();
    assert_eq!(read(&stdout).errors["b"][0].line, None);
}

/// A primary span in a dependency's file with no expansion back to the target: no line, not an endless walk.
#[test]
fn a_span_elsewhere_with_no_expansion_has_no_line() {
    let message = json!({ "level": "error", "code": { "code": "E0277" }, "message": "bound",
        "spans": [{ "file_name": "/registry/serde/de.rs", "line_start": 3, "is_primary": true, "expansion": null }],
        "children": [] });
    let stdout =
        json!({ "reason": "compiler-message", "target": test_target("b"), "message": message })
            .to_string();
    assert_eq!(read(&stdout).errors["b"][0].line, None);
}

/// A crashed compiler's message is not one more error of its target: the target's list is not whole.
#[test]
fn an_internal_compiler_error_keeps_cargo_from_the_targets() {
    let message = json!({ "level": "error: internal compiler error", "code": null, "message": "unexpected panic",
        "rendered": "error: internal compiler error: unexpected panic", "spans": [], "children": [] });
    let stdout =
        json!({ "reason": "compiler-message", "target": test_target("b"), "message": message })
            .to_string();
    let got = read(&stdout);
    assert_eq!(
        got.broken,
        ["error: internal compiler error: unexpected panic"]
    );
    assert!(got.errors.is_empty());
}
