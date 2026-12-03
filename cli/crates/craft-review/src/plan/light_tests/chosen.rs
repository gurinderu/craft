//! What a light plan counts as chosen for the change, which keeps it from the fallback: a pick of the
//! scout's that survived the plan, an optional lens the run bought; not an always lens the scout did
//! not pick, nor strict mode's own maintainability.

use super::{Ask, LIGHT, has, planned, rust_tests};

/// The fallback is decided after the signal gate: a pick the gate holds back for want of its
/// signal is no lens chosen for the change.
#[test]
fn a_pick_its_signal_holds_back_leaves_the_roster_not_the_always_lens_alone() {
    let (p, files) = rust_tests();
    let got = planned(
        &p,
        &files,
        &Ask {
            picks: &["performance"],
            ..LIGHT
        },
    );
    assert!(!has(&got, "performance"), "{got:?}");
    assert_eq!(
        got.signal_skipped,
        ["money", "performance", "maintainability"]
    );
    for l in ["tests", "errors", "security", "correctness"] {
        assert!(has(&got, l), "{l}: {:?}", got.lenses);
    }
}

/// An always lens the scout picked is chosen: the light pass runs it alone, no more than the full
/// plan of the same change, which runs it with the always intent lens.
#[test]
fn an_always_lens_the_scout_picked_is_chosen_and_takes_no_roster() {
    let (p, files) = rust_tests();
    let picks: &[&str] = &["correctness"];
    let got = planned(&p, &files, &Ask { picks, ..LIGHT });
    assert_eq!(got.lenses, ["correctness"]);
    let full = planned(
        &p,
        &files,
        &Ask {
            picks,
            light: false,
            ..LIGHT
        },
    );
    assert_eq!(full.lenses, ["correctness", "intent"]);
}

/// A scout that picked nothing leaves the security floor, as the full plan has it, scoped: no
/// fallback past it.
#[test]
fn a_scout_that_picked_nothing_keeps_the_scoped_security_floor() {
    let (p, files) = rust_tests();
    let got = planned(&p, &files, &LIGHT);
    assert_eq!(
        got.lenses,
        ["correctness", "security", "concurrency", "errors", "safety"]
    );
}

/// Strict mode's own maintainability is no lens chosen for the change: beside the always lenses
/// alone, the light pass falls back to the roster and keeps it.
#[test]
fn strict_mode_maintainability_alone_beside_the_always_lenses_falls_back() {
    let (p, files) = rust_tests();
    let got = planned(
        &p,
        &files,
        &Ask {
            picks: &["invariants"],
            strict: true,
            ..LIGHT
        },
    );
    for l in [
        "maintainability",
        "tests",
        "errors",
        "security",
        "correctness",
    ] {
        assert!(has(&got, l), "{l}: {:?}", got.lenses);
    }
}

/// An optional lens the run bought is chosen: the light pass runs it with the always lens it keeps,
/// no roster.
#[test]
fn an_optional_lens_the_run_bought_is_chosen() {
    let (p, files) = rust_tests();
    let optional = ["rust-api-idioms".to_owned()];
    let got = planned(
        &p,
        &files,
        &Ask {
            picks: &["invariants"],
            optional: &optional,
            ..LIGHT
        },
    );
    assert_eq!(got.lenses, ["correctness", "api-idioms"]);
}

/// Strict mode makes no other lens automatic: the security floor a scout that picked nothing leaves
/// is still chosen, and strict mode only adds its maintainability to it.
#[test]
fn strict_mode_leaves_the_security_floor_chosen() {
    let (p, files) = rust_tests();
    let got = planned(
        &p,
        &files,
        &Ask {
            strict: true,
            ..LIGHT
        },
    );
    assert_eq!(
        got.lenses,
        [
            "correctness",
            "security",
            "concurrency",
            "errors",
            "safety",
            "maintainability"
        ]
    );
}
