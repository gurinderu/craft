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

#[test]
fn a_rows_file_is_read_from_the_repositorys_top_however_it_is_spelled() {
    let (t, head) = repo();
    let top = super::git(t.path(), &["rev-parse", "--show-toplevel"]);
    write(t.path(), "src/a.rs", "1\n");
    let rows = [
        covered("./src/a.rs"),
        covered("src/"),
        covered(&format!("{top}/src/a.rs")),
        covered("./src/b.rs"),
        covered(&format!("{top}/src/b.rs")),
        covered("sub/"),
    ];
    assert_eq!(quiet(t.path(), &head, &rows), [3, 4, 5].into());
}

#[test]
fn a_row_outside_the_repository_is_judged_again_and_spares_the_rest() {
    let (t, head) = repo();
    let rows = [
        covered("../elsewhere.rs"),
        covered("/nowhere/src/b.rs"),
        covered(":(glob)**"),
        covered("src/b.rs"),
    ];
    assert_eq!(quiet(t.path(), &head, &rows), [3].into());
}

#[test]
fn a_review_run_from_a_subdirectory_reads_each_rows_file_from_the_repositorys_top() {
    let (t, head) = repo();
    write(t.path(), "src/a.rs", "1\n");
    write(t.path(), "src/c.rs", "new\n");
    write(t.path(), "cli/new.rs", "new\n");
    super::git(t.path(), &["mv", "src/b.rs", "src/z.rs"]);
    let rows = [
        covered("src/a.rs"),
        covered("src/b.rs"),
        covered("src/z.rs"),
        covered("src/c.rs"),
        covered("cli/new.rs"),
        covered("cli/rust-toolchain.toml"),
        covered("flake.lock"),
    ];
    let quiet_rows: std::collections::BTreeSet<usize> = [5, 6].into();
    assert_eq!(quiet(t.path(), &head, &rows), quiet_rows, "from the top");
    for sub in ["cli", "src"] {
        assert_eq!(
            quiet(&t.path().join(sub), &head, &rows),
            quiet_rows,
            "from {sub}/"
        );
    }
}

#[test]
fn a_file_renamed_away_is_a_change() {
    let (t, head) = repo();
    super::git(t.path(), &["mv", "src/a.rs", "src/z.rs"]);
    // Both names in one look: git would pair them as a rename and print only the new one.
    let rows = [
        covered("src/a.rs"),
        covered("src/z.rs"),
        covered("src/b.rs"),
    ];
    assert_eq!(quiet(t.path(), &head, &rows), [2].into());
}
