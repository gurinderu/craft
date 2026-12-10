use super::super::extract::Block;
use super::super::skip::{Expect, Prepared, is_code, prepare};
use super::lines;

fn block(attrs: &[&str], body: &str) -> Block {
    Block {
        file: "skills/a.md".to_owned(),
        line: 1,
        attrs: attrs.iter().map(|a| (*a).to_owned()).collect(),
        body: lines(body),
    }
}

fn skipped(attrs: &[&str], body: &str) -> String {
    match prepare(&block(attrs, body)) {
        Prepared::Skip(why) => why,
        Prepared::Check { .. } => panic!("checked: {body}"),
    }
}

fn checked(attrs: &[&str], body: &str) -> (Vec<String>, Expect) {
    match prepare(&block(attrs, body)) {
        Prepared::Check { lines, expect } => (lines, expect),
        Prepared::Skip(why) => panic!("skipped ({why}): {body}"),
    }
}

#[test]
fn a_plain_block_is_checked_as_written() {
    assert_eq!(
        checked(&[], "let a = 1;"),
        (lines("let a = 1;"), Expect::Compiles)
    );
    assert_eq!(checked(&["no_run"], "f();").1, Expect::Compiles);
}

#[test]
fn ignore_is_skipped_and_compile_fail_expects_its_codes() {
    assert_eq!(skipped(&["ignore"], "f();"), "fenced `ignore`");
    let (_, expect) = checked(&["compile_fail", "E0382", "edition2024"], "f(); // ✗");
    assert_eq!(expect, Expect::Fails(vec!["E0382".to_owned()]));
}

#[test]
fn a_bad_section_is_blanked_up_to_the_good_one() {
    let body = "// Bad — floats\nlet t: f64 = 0.1;\n\n// Good — exact\nlet t = dec!(0.1);";
    let (got, _) = checked(&[], body);
    assert_eq!(got, ["", "", "", "// Good — exact", "let t = dec!(0.1);"]);
    let fix = "// BAD\nx();\n// Fix: y\ny();";
    assert_eq!(checked(&[], fix).0, ["", "", "// Fix: y", "y();"]);
}

#[test]
fn a_word_that_only_starts_like_bad_opens_no_section() {
    assert_eq!(
        checked(&[], "// Badge counts\nf();").0,
        ["// Badge counts", "f();"]
    );
}

#[test]
fn a_block_all_bad_is_skipped() {
    assert!(skipped(&[], "// Bad — moved\nlet s = x;").contains("under a `// Bad` comment"));
}

#[test]
fn a_line_marked_wrong_skips_the_block_but_a_commented_out_one_does_not() {
    assert!(skipped(&[], "a(); // ✗ panics\nb(); // ✓").contains("marked ✗"));
    assert!(skipped(&[], "a(); // ❌").contains("marked ✗"));
    assert_eq!(checked(&[], "f();\n// g(); // ❌ won't compile").0.len(), 2);
}

#[test]
fn a_bad_section_holding_the_mark_leaves_the_good_side_checked() {
    let body = "// Bad\nlet x = a(); // ✗\n// Good\nlet x = b(); // ✓";
    assert_eq!(checked(&[], body).0[3], "let x = b(); // ✓");
}

#[test]
fn a_left_out_crate_is_skipped_only_as_a_path_root() {
    assert!(skipped(&[], "let r = sqlx::query(q);").starts_with("needs crate `sqlx`"));
    assert!(skipped(&[], "tonic::include_proto!(\"x\");").contains("`tonic`"));
    assert!(skipped(&[], "fuzz(|d| libfuzzer_sys::x!(d));").contains("libfuzzer_sys"));
    checked(&[], "let p = my_sqlx::pool();");
    checked(&[], "let p = crate::sqlx::pool();");
    checked(&[], "let sqlx = 1;");
    checked(&[], "// sqlx::query is left out\nf();");
}

#[test]
fn crate_kinds_the_example_crate_cannot_be_are_skipped() {
    assert!(skipped(&[], "#![feature(never_type)]").contains("nightly"));
    assert!(skipped(&[], "#![no_std]\nfn f() {}").contains("no_std"));
    assert!(skipped(&[], "#![no_main]").contains("no_main"));
    assert!(skipped(&[], "use proc_macro::TokenStream;").contains("proc-macro"));
    assert!(skipped(&[], "let e = syn::Error::new(s, m);").contains("proc-macro"));
    assert!(skipped(&[], "let t = quote! { x };").contains("proc-macro"));
}

#[test]
fn bare_ellipsis_is_pseudocode_but_an_elision_comment_or_string_is_not() {
    assert!(skipped(&[], "let v = f(...);").contains("pseudocode"));
    assert!(skipped(&[], "let v = f(|_| …);").contains("pseudocode"));
    checked(
        &[],
        "fn f() -> u8 { /* ... */ }\nlet s = \"...\"; // and ...",
    );
}

#[test]
fn arms_cut_out_of_a_match_are_skipped() {
    assert!(skipped(&[], "E::A(e) => {\n    f(e)\n}").contains("match's arms"));
    checked(&[], "let x = match y { A => 1, _ => 2 };");
}

#[test]
fn an_error_code_is_e_and_four_digits() {
    assert!(is_code("E0382"));
    assert!(!is_code("E038"));
    assert!(!is_code("E03822"));
    assert!(!is_code("X0382"));
    assert!(!is_code("unused_variables"));
}

/// A `compile_fail` block is checked whole: its `// Bad` comment is what it shows failing, not a section to drop.
#[test]
fn a_compile_fail_block_keeps_its_bad_section() {
    let body = "// Bad — `s` moved\nlet s = x;\ndrop(s);\ndrop(s);";
    let (got, expect) = checked(&["compile_fail", "E0382"], body);
    assert_eq!(got, lines(body));
    assert_eq!(expect, Expect::Fails(vec!["E0382".to_owned()]));
}
