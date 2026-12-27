//! The last two of the retired rust-audit's briefs reach the agent as distinct whole-scope dimensions.

use super::{Dimensions, ctx, dimension_prompt, state};

#[test]
fn rust_tests_cov_carries_coverage_rustdoc_doctests_and_honest_non_execution() {
    let p = dimension_prompt(&ctx(None), &state(Dimensions::default()), "rust-tests-cov").unwrap();
    for required in [
        "cargo llvm-cov --locked --summary-only",
        "cargo doc --locked --no-deps",
        "cargo test --locked --doc",
        "worst-covered files",
        "broken intra-doc links",
        "failing doctests",
        "Do NOT run cargo mutants",
        "rust-review/testing.md rubric",
        "rust-review/idioms.md rubric",
        "blocked.couldNotLook",
        "none of coverage, doc build or doctests ran",
        "never install a tool",
        "Set `source` to \"rust-tests-cov\"",
    ] {
        assert!(p.contains(required), "missing {required}: {p}");
    }
}

#[test]
fn rust_contracts_carries_every_edge_and_the_old_boundary_checks() {
    let p = dimension_prompt(&ctx(None), &state(Dimensions::default()), "rust-contracts").unwrap();
    for required in [
        "cargo metadata --locked --format-version 1",
        "cargo metadata --no-deps --format-version 1",
        "every intra-workspace dependency edge",
        "caller → callee",
        "signatures and types",
        "error and panic contracts",
        "documented invariants and trait laws",
        "semver/breaking-change compatibility",
        "rust-review skill",
        "rust-review/errors.md rubric",
        "rust-review/traits.md rubric",
        "no intra-workspace edges",
        "blocked.couldNotLook",
        "Set `source` to \"rust-contracts\"",
    ] {
        assert!(p.contains(required), "missing {required}: {p}");
    }
}
