//! What the floor is measured over, and whether the run applies it: the two ways a change could lower the real
//! floor while the file's number stays put — a narrower `mutate`, or `thresholds` that no longer come from the file.

use super::super::check;
use super::super::config::CONFIG;
use super::super::floor::FILE;
use super::repo::{DERIVED, floor_text, repo};

const MUTATE: [&str; 3] = [
    "integrations/shared/**/*.mjs",
    "!integrations/shared/**/*.test.mjs",
    "!integrations/shared/engine-harness.mjs",
];

/// One side of a comparison: its `mutate` and its Stryker config; the floor itself is 70 on both.
struct Side<'a> {
    mutate: &'a [&'a str],
    config: &'a str,
}

const SAME: Side<'static> = Side {
    mutate: &MUTATE,
    config: DERIVED,
};

/// The problems with `head` in the working tree against `base` committed, or against no base when `compare` is false.
fn problems(base: &Side<'_>, head: &Side<'_>, compare: bool) -> Vec<String> {
    let (b, h) = (floor_text(70.0, base.mutate), floor_text(70.0, head.mutate));
    let (root, sha) = repo(
        &[(FILE, &b), (CONFIG, base.config)],
        &[(FILE, &h), (CONFIG, head.config)],
    );
    check(root.path(), compare.then_some(sha.as_str()))
}

fn against(base: &Side<'_>, head: &Side<'_>) -> Vec<String> {
    problems(base, head, true)
}

fn mutate(m: &[&str]) -> Vec<String> {
    m.iter().map(|g| (*g).to_owned()).collect()
}

#[test]
fn an_unchanged_scope_passes() {
    assert!(against(&SAME, &SAME).is_empty());
}

#[test]
fn a_glob_dropped_from_mutate_fails() {
    let dropped = ["integrations/shared/x.mjs", MUTATE[1], MUTATE[2]];
    assert!(
        !against(
            &SAME,
            &Side {
                mutate: &dropped,
                ..SAME
            }
        )
        .is_empty()
    );
}

#[test]
fn an_exclusion_added_to_mutate_fails() {
    let more = [&MUTATE[..], &["!integrations/shared/review-*.mjs"]].concat();
    assert!(
        !against(
            &SAME,
            &Side {
                mutate: &more,
                ..SAME
            }
        )
        .is_empty()
    );
}

/// Stryker applies `mutate` in order — an exclusion unmarks what came before it, an include after it marks again —
/// so the same globs in another order can measure fewer files.
#[test]
fn an_include_after_an_exclusion_fails_with_a_base_and_without_one() {
    let reincluded = [MUTATE[0], MUTATE[1], "integrations/shared/x.test.mjs"];
    let head = Side {
        mutate: &reincluded,
        ..SAME
    };
    assert!(!against(&SAME, &head).is_empty());
    assert!(!problems(&SAME, &head, false).is_empty());
}

#[test]
fn narrowing_by_reordering_the_same_globs_fails() {
    let base = [MUTATE[0], MUTATE[1], "integrations/shared/x.test.mjs"];
    let reordered = [MUTATE[0], "integrations/shared/x.test.mjs", MUTATE[1]];
    assert!(
        !against(
            &Side {
                mutate: &base,
                ..SAME
            },
            &Side {
                mutate: &reordered,
                ..SAME
            }
        )
        .is_empty()
    );
}

#[test]
fn widening_mutate_passes_a_glob_added_an_exclusion_removed() {
    let added = [&["integrations/claude-code/workflows/*.js"], &MUTATE[..]].concat();
    assert!(
        against(
            &SAME,
            &Side {
                mutate: &added,
                ..SAME
            }
        )
        .is_empty()
    );
    let fewer = [MUTATE[0], MUTATE[1]];
    assert!(
        against(
            &SAME,
            &Side {
                mutate: &fewer,
                ..SAME
            }
        )
        .is_empty()
    );
}

#[test]
fn a_config_whose_break_is_a_literal_or_absent_or_whose_mutate_is_not_the_file_s_fails() {
    let m = serde_json::to_string(&mutate(&MUTATE)).unwrap();
    let literal = format!(
        "export default {{ mutate: {m}, thresholds: {{ high: 80, low: 70, break: 0 }} }}\n"
    );
    let none = format!("export default {{ mutate: {m} }}\n");
    let narrow = DERIVED.replace("mutate: f.mutate", "mutate: ['integrations/shared/x.mjs']");
    for config in [&literal, &none, &narrow] {
        assert!(
            !against(&SAME, &Side { config, ..SAME }).is_empty(),
            "{config}"
        );
    }
}

#[test]
fn without_a_base_a_config_that_does_not_apply_the_floor_still_fails() {
    let m = serde_json::to_string(&mutate(&MUTATE)).unwrap();
    let config = format!("export default {{ mutate: {m}, thresholds: {{ break: 0 }} }}\n");
    assert!(
        !problems(
            &SAME,
            &Side {
                config: &config,
                ..SAME
            },
            false
        )
        .is_empty()
    );
}
