use serde_json::json;

use super::super::quiet;
use super::{covered, repo, write};
use crate::ledger::LedgerRow;

#[test]
fn only_a_clippy_or_lens_finding_has_its_cover_carried_quiet() {
    let (t, head) = repo();
    let by = |lens: &str| LedgerRow {
        source: lens.into(),
        sources: Some(vec![json!(lens)]),
        ..covered("src/a.rs")
    };
    let rows = [
        "clippy",
        "clippy-pedantic",
        "errors",
        "statix",
        "deadnix",
        "fmt",
        "semgrep",
    ]
    .map(by);
    assert_eq!(
        quiet(t.path(), &head, &rows),
        [0, 1, 2].into(),
        "no other tool's configuration is watched"
    );
}

#[test]
fn each_row_is_judged_by_its_own_file_in_one_look() {
    let (t, head) = repo();
    write(t.path(), "src/a.rs", "1\n");
    write(t.path(), "src/c.rs", "new\n");
    let rows = [
        covered("src/a.rs"),
        covered("src/b.rs"),
        covered(""),
        covered("src/c.rs"),
        covered("src"),
        covered("sub"),
    ];
    assert_eq!(quiet(t.path(), &head, &rows), [1, 5].into());
}
