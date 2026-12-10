use super::super::baseline::Signature;
use super::super::classify::Class;
use super::super::diags::{Checked, Diag};
use super::super::extract::Block;
use super::super::judge::{Sent, judge};
use super::super::shape::shape;
use super::super::skip::Expect;
use super::lines;

/// A block of items on Markdown lines 11–13, sent as `name`.
pub fn sent(name: &str, expect: Expect) -> Sent {
    let body = lines("fn f() -> u8 {\n    \"x\"   \n}");
    Sent {
        name: name.to_owned(),
        shaped: shape("skills/a.md:10", &body),
        block: Block {
            file: "skills/a.md".to_owned(),
            line: 10,
            attrs: vec![],
            body,
        },
        expect,
    }
}

/// An error at the target's line 2, the block's second line.
pub fn err(code: &str, message: &str) -> Diag {
    Diag {
        code: Some(code.to_owned()),
        message: message.to_owned(),
        line: Some(2),
        column: None,
        trait_scope: false,
    }
}

pub fn checked(errors: &[(&str, Diag)], clean: &[&str]) -> Checked {
    let mut out = Checked::default();
    for (name, d) in errors {
        out.errors
            .entry((*name).to_owned())
            .or_default()
            .push(d.clone());
    }
    out.clean = clean.iter().map(|c| (*c).to_owned()).collect();
    out
}

#[test]
fn a_clean_block_passes_and_failures_are_classed_and_told_at_their_markdown_line() {
    let blocks = [
        sent("a", Expect::Compiles),
        sent("b", Expect::Compiles),
        sent("c", Expect::Compiles),
    ];
    let said = checked(
        &[
            ("b", err("E0425", "cannot find value `x`")),
            ("c", err("E0308", "mismatched types")),
        ],
        &["a"],
    );
    let got = judge(&blocks, &said);
    assert_eq!(got.passed, 1);
    assert_eq!(
        got.failed[&Class::Fragment],
        [["skills/a.md:12: E0425 cannot find value `x`"]]
    );
    assert_eq!(
        got.failed[&Class::Suspect],
        [["skills/a.md:12: E0308 mismatched types"]]
    );
    assert_eq!(
        got.suspects.into_iter().collect::<Vec<_>>(),
        [Signature {
            file: "skills/a.md".to_owned(),
            code: "E0308".to_owned(),
            line: "\"x\"".to_owned(),
        }]
    );
    assert!(got.problems.is_empty());
}

#[test]
fn a_suspect_block_is_told_by_each_suspect_and_only_its_suspects_are_signed() {
    let said = checked(
        &[
            ("a", err("E0308", "mismatched types")),
            ("a", err("E0425", "cannot find value `y`")),
            (
                "a",
                Diag {
                    code: None,
                    message: "expected `;`".to_owned(),
                    ..err("", "")
                },
            ),
        ],
        &[],
    );
    let got = judge(&[sent("a", Expect::Compiles)], &said);
    assert_eq!(got.failed[&Class::Suspect][0].len(), 2);
    let codes: Vec<String> = got.suspects.into_iter().map(|s| s.code).collect();
    assert_eq!(codes, ["E0308", "expected `;`"]);
}

#[test]
fn a_block_the_compiler_never_reached_is_a_problem() {
    let got = judge(&[sent("a", Expect::Compiles)], &Checked::default());
    assert_eq!(
        got.problems,
        ["skills/a.md:10: the compiler gave no result for it"]
    );
    assert_eq!(got.passed, 0);
    assert!(got.unreached);
    let reached = judge(&[sent("a", Expect::Compiles)], &checked(&[], &["a"]));
    assert!(!reached.unreached);
}

#[test]
fn a_block_whose_only_error_is_the_closing_summary_passes() {
    let summary = Diag {
        code: None,
        line: None,
        ..err("", "aborting due to 1 previous error")
    };
    assert_eq!(
        judge(
            &[sent("a", Expect::Compiles)],
            &checked(&[("a", summary)], &[])
        )
        .passed,
        1
    );
}
