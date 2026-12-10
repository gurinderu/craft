use super::super::elide::elide;
use super::super::shape::{WRAP_OPEN, shape};
use super::lines;

/// The target's lines.
fn target(body: &str) -> Vec<String> {
    lines(&shape("skills/a.md:3", &lines(body)).text)
}

#[test]
fn items_alone_stand_as_written_under_a_header() {
    let s = shape(
        "skills/a.md:3",
        &lines("#[derive(Debug)]\nstruct A;\n\nfn main() {}"),
    );
    assert_eq!(
        lines(&s.text),
        [
            "// skills/a.md:3",
            "#[derive(Debug)]",
            "struct A;",
            "",
            "fn main() {}"
        ]
    );
    assert_eq!(s.map, [None, Some(0), Some(1), Some(2), Some(3)]);
    assert_eq!(s.wrap, None);
}

#[test]
fn statements_go_in_the_wrapper_and_items_stay_at_the_top_each_on_its_own_line() {
    let s = shape(
        "x",
        &lines("use std::fs;\nlet t = fs::read(p)?;\nfn f() {}\nf();"),
    );
    assert_eq!(
        lines(&s.text),
        [
            "// x",
            "use std::fs;",
            "",
            "fn f() {}",
            "",
            WRAP_OPEN,
            "",
            "let t = fs::read(p)?;",
            "",
            "f();",
            ";",
            "Ok(())",
            "}"
        ]
    );
    assert_eq!(s.wrap, Some(5));
    assert_eq!(s.map[7], Some(1));
    assert_eq!(s.map[3], Some(2));
    assert_eq!(s.map[10], None);
}

#[test]
fn an_attribute_or_comment_goes_with_the_node_after_it() {
    let got = target("/// doc\n#[allow(dead_code)]\nfn f() {}\n// say\nlet x = 1;");
    assert_eq!(got[1..4], ["/// doc", "#[allow(dead_code)]", "fn f() {}"]);
    assert_eq!(got[4..7], ["", "", WRAP_OPEN]);
    assert_eq!(got[10..12], ["// say", "let x = 1;"]);
}

#[test]
fn item_macros_are_items_and_other_macros_statements() {
    let got = target("criterion_group!(benches, f);\nproptest! { }\nprintln!(\"x\");");
    assert_eq!(
        got[1..3],
        ["criterion_group!(benches, f);", "proptest! { }"]
    );
    assert_eq!(got[3..5], ["", WRAP_OPEN]);
    assert_eq!(got[7], "println!(\"x\");");
}

#[test]
fn an_item_and_a_statement_on_one_line_or_a_parse_error_wrap_the_whole_block() {
    for body in ["fn f() {} let x = f();", "let x = ;\nfn g() {}"] {
        let got = target(body);
        assert_eq!(got[1], WRAP_OPEN, "{body}");
        assert_eq!(got.len(), lines(body).len() + 5, "{body}");
    }
}

#[test]
fn an_elided_function_body_becomes_todo_on_its_line() {
    let (got, elided_impls) = elide(&lines(
        "fn a() -> u8 { /* ... */ }\nfn b() -> u8 { /* the work */ }\nfn c() { x(); /* ... */ }",
    ));
    assert_eq!(
        got,
        [
            "fn a() -> u8 { todo!() }",
            "fn b() -> u8 { todo!() }",
            "fn c() { x(); /* ... */ }"
        ]
    );
    assert!(elided_impls.is_empty());
}

#[test]
fn two_comments_in_one_body_leave_one_todo() {
    let (got, _) = elide(&lines("fn a() -> u8 { /* a */ /* b */ }"));
    assert_eq!(got, ["fn a() -> u8 { todo!()  }"]);
}

#[test]
fn an_elided_impl_body_is_reported_at_its_line_not_rewritten() {
    let body = lines("struct W;\nimpl Display for W { /* ... */ }");
    let (got, elided_impls) = elide(&body);
    assert_eq!(got, body);
    assert_eq!(elided_impls, [1]);
    assert_eq!(shape("x", &body).elided_impls, [1]);
    assert!(elide(&lines("impl M for W {}")).1.is_empty());
}

/// A trait or module body left to comments is not an impl's: the items an impl of it misses stay the example's.
#[test]
fn an_elided_trait_or_module_body_is_not_an_elided_impl() {
    assert!(
        elide(&lines("trait T { /* ... */ }\nmod m { /* ... */ }"))
            .1
            .is_empty()
    );
}
