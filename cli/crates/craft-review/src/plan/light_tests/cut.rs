//! What a light pass makes of its full plan: the same lenses less the whole-diff ones the change does
//! not call for, one round, and nothing in their place (realm @nick/craft, node #880).

use super::{Ask, LIGHT, planned, rust_tests};
use crate::profile::Profile;

/// The full plan of the same ask.
fn full(p: &Profile, files: &[String], ask: &Ask<'_>) -> Vec<String> {
    planned(
        p,
        files,
        &Ask {
            light: false,
            ..*ask
        },
    )
    .lenses
}

/// The full plan less `cut`.
fn less(lenses: &[String], cut: &[&str]) -> Vec<String> {
    lenses
        .iter()
        .filter(|l| !cut.contains(&l.as_str()))
        .cloned()
        .collect()
}

/// The full plan less every whole-diff lens of `p`: what a change of only tests leaves, which calls
/// for none of them.
fn per_file(p: &Profile, lenses: &[String]) -> Vec<String> {
    let whole = p.flagged(|l| l.whole_diff);
    let whole: Vec<&str> = whole.iter().map(String::as_str).collect();
    less(lenses, &whole)
}

#[test]
fn a_light_pass_cuts_the_whole_diff_lens_the_change_does_not_call_for() {
    let p = Profile::load("rust").unwrap();
    let files = ["src/lib.rs".to_owned()];
    let ask = Ask {
        picks: &["invariants"],
        ..LIGHT
    };
    let all = full(&p, &files, &ask);
    assert!(all.iter().any(|l| l == "invariants"), "{all:?}");
    let got = planned(&p, &files, &ask);
    assert_eq!(got.lenses, less(&all, &["invariants"]));
    assert_eq!(got.light_skipped, ["invariants"]);
    assert_eq!(got.max_rounds, 1);
}

/// A light plan left with only the always lenses takes no roster in place of what it cut.
#[test]
fn a_light_pass_left_with_little_takes_no_roster() {
    let (p, files) = rust_tests();
    for (picks, strict) in [
        (&["invariants"][..], false),
        (&["invariants"], true),
        (&["performance"], false),
    ] {
        let ask = Ask {
            picks,
            strict,
            ..LIGHT
        };
        let got = planned(&p, &files, &ask);
        assert_eq!(
            got.lenses,
            per_file(&p, &full(&p, &files, &ask)),
            "{picks:?} strict={strict}"
        );
        for l in ["security", "errors", "safety", "concurrency"] {
            assert!(!got.lenses.iter().any(|x| x == l), "{l}: {got:?}");
        }
    }
}

/// A scout that picked nothing leaves the security floor, as the full plan has it, scoped.
#[test]
fn a_scout_that_picked_nothing_keeps_the_scoped_security_floor() {
    let (p, files) = rust_tests();
    let got = planned(&p, &files, &LIGHT);
    assert_eq!(got.lenses, per_file(&p, &full(&p, &files, &LIGHT)));
    for l in ["correctness", "security", "errors", "safety", "tests"] {
        assert!(got.lenses.iter().any(|x| x == l), "{l}: {got:?}");
    }
}

/// A part of nothing but data: the data rule puts back the always lens that reads it, which the
/// full plan runs too, and it is no longer named skipped.
#[test]
fn a_light_pass_over_only_data_keeps_what_the_full_plan_reads_it_with() {
    let p = Profile::load("general").unwrap();
    let files = ["schemas/a.json".to_owned()];
    let ask = Ask {
        picks: &["errors"],
        ..LIGHT
    };
    let got = planned(&p, &files, &ask);
    assert_eq!(got.lenses, ["intent"]);
    assert_eq!(got.lenses, full(&p, &files, &ask));
    assert!(got.light_skipped.is_empty(), "{got:?}");
    assert_eq!(got.data_skipped, ["errors", "correctness"]);
}
