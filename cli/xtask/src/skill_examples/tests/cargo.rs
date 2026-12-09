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
            "expansion": { "span": span("tests/b.rs", 12, false) } }],
        "children": [{ "message": "items from traits can only be used if the trait is in scope" }],
    });
    let stdout =
        json!({ "reason": "compiler-message", "target": test_target("b"), "message": message })
            .to_string();
    let d = &read(&stdout).errors["b"][0];
    assert_eq!(d.line, Some(11));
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

#[test]
fn lays_the_crate_keeps_an_unchanged_file_and_drops_a_block_gone() {
    use super::super::cargo::{CRATE, Target, lay};
    use crate::scratch::{dir, put};
    let (root, out) = (dir(), dir());
    put(root.path(), &format!("{CRATE}/Cargo.toml"), "[package]");
    put(root.path(), &format!("{CRATE}/Cargo.lock"), "# lock");
    let target = |name: &str, text: &str| Target {
        name: name.to_owned(),
        text: text.to_owned(),
    };
    lay(
        root.path(),
        out.path(),
        &[target("a", "fn a() {}"), target("b", "fn b() {}")],
    )
    .unwrap();
    let a = out.path().join("tests/a.rs");
    let stamp = std::fs::metadata(&a).unwrap().modified().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));
    lay(root.path(), out.path(), &[target("a", "fn a() {}")]).unwrap();
    assert_eq!(std::fs::metadata(&a).unwrap().modified().unwrap(), stamp);
    assert!(!out.path().join("tests/b.rs").exists());
    assert_eq!(
        std::fs::read_to_string(out.path().join("Cargo.lock")).unwrap(),
        "# lock"
    );
    assert_eq!(
        std::fs::read_to_string(out.path().join("lib.rs")).unwrap(),
        ""
    );
    lay(root.path(), out.path(), &[target("a", "fn a2() {}")]).unwrap();
    assert_eq!(std::fs::read_to_string(&a).unwrap(), "fn a2() {}");
}

#[test]
fn refuses_to_lay_the_crate_at_a_relative_directory() {
    use super::super::cargo::lay;
    let root = crate::scratch::dir();
    let refused = lay(
        root.path(),
        std::path::Path::new("no-such-relative-crate-dir"),
        &[],
    )
    .unwrap_err();
    assert!(refused.to_string().contains("not absolute"), "{refused}");
    assert!(!std::path::Path::new("no-such-relative-crate-dir").exists());
}

#[test]
fn the_scratch_directory_is_the_checkouts_own() {
    let root = std::path::Path::new("/r");
    assert_eq!(
        super::super::cargo::scratch(root),
        root.join("cli/target/skill-examples")
    );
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

/// A directory left among the scratch crate's test files is cleared like a stale file, not a run's failure.
#[test]
fn a_stale_directory_among_the_test_files_is_removed() {
    use super::super::cargo::{CRATE, lay};
    use crate::scratch::{dir, put};
    let (root, out) = (dir(), dir());
    put(root.path(), &format!("{CRATE}/Cargo.toml"), "[package]");
    put(root.path(), &format!("{CRATE}/Cargo.lock"), "# lock");
    put(out.path(), "tests/leftover/x.rs", "");
    lay(root.path(), out.path(), &[]).unwrap();
    assert!(!out.path().join("tests/leftover").exists());
}
