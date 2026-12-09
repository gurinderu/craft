use super::super::extract::{Block, blocks};
use super::super::text::{code_lines, line_comment};
use super::lines;

#[test]
fn finds_rust_blocks_with_their_line_and_attributes() {
    let md = "# T\n\n```rust\nlet a = 1;\n```\n\n```toml\nx = 1\n```\n\n```rust,compile_fail,E0382\nf();\n```\n";
    let got = blocks("skills/a.md", md);
    assert_eq!(
        got,
        [
            Block {
                file: "skills/a.md".to_owned(),
                line: 3,
                attrs: vec![],
                body: lines("let a = 1;"),
            },
            Block {
                file: "skills/a.md".to_owned(),
                line: 11,
                attrs: vec!["compile_fail".to_owned(), "E0382".to_owned()],
                body: lines("f();"),
            },
        ]
    );
    assert_eq!(got[1].md_line(0), 12);
    assert_eq!(got[1].at(), "skills/a.md:11");
}

#[test]
fn an_indented_fence_loses_its_indent_and_space_separated_words_count() {
    let md = "- item\n\n  ```rust ignore\n  fn f() {}\n      x\n  ```\n";
    let got = blocks("a.md", md);
    assert_eq!(got[0].attrs, ["ignore"]);
    assert_eq!(got[0].body, ["fn f() {}", "    x"]);
}

#[test]
fn a_rust_fence_inside_a_longer_fence_is_not_a_block() {
    let md = "````markdown\n```rust\nlet x = 1;\n```\n````\n```rust\nlet y = 2;\n```\n";
    let got = blocks("a.md", md);
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].body, ["let y = 2;"]);
    assert_eq!(got[0].line, 6);
}

#[test]
fn a_tilde_fence_and_a_block_left_open_are_read() {
    let md = "~~~rust\na();\n~~~\n```rust\nb();\nc();";
    let got = blocks("a.md", md);
    assert_eq!(got[0].body, ["a();"]);
    assert_eq!(got[1].body, ["b();", "c();"]);
}

#[test]
fn a_closing_fence_needs_as_many_marks_and_nothing_after() {
    let md = "````rust\n```\n``` x\n````\n";
    assert_eq!(blocks("a.md", md)[0].body, ["```", "``` x"]);
}

#[test]
fn a_word_starting_with_rust_is_not_rust() {
    assert!(blocks("a.md", "```rusty\nx\n```\n").is_empty());
}

#[test]
fn code_lines_drop_comments_and_empty_strings() {
    let got = code_lines(&lines(
        "let s = \"a // b\"; // c\nf(/* x */ 1); /* open\nstill */ g();\nh(\"q\\\"r\");",
    ));
    assert_eq!(got, ["let s = \"\"; ", "f(   1);  ", "  g();", "h(\"\");"]);
}

#[test]
fn a_line_comment_is_whole_line_and_not_a_doc_comment() {
    assert_eq!(line_comment("  // Bad — x "), Some("Bad — x"));
    assert_eq!(line_comment("/// docs"), None);
    assert_eq!(line_comment("//! docs"), None);
    assert_eq!(line_comment("x(); // tail"), None);
}
