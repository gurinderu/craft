//! The roster the fallback takes, filtered as the plan was: scoped, no metrics lens without a
//! code-metrics index, none that reads nothing of a data-only part; and the allowed list still cuts it.

use super::{Ask, LIGHT, has, planned, rust_tests};
use crate::composition::allow::{Allowed, cut};
use crate::profile::Profile;

/// The light fallback holds with always lenses: a light pass whose plan keeps nothing beyond them
/// for the change itself takes the scoped roster, joined to them.
#[test]
fn a_light_pass_that_keeps_only_the_always_lenses_falls_back_to_the_scoped_roster() {
    for (id, file, pick, roster) in [
        (
            "rust",
            "tests/a.rs",
            "invariants",
            ["tests", "errors", "security"],
        ),
        (
            "nix",
            "tests/a.nix",
            "compat",
            ["purity", "injection", "security"],
        ),
        (
            "general",
            "tests/test_a.py",
            "invariants",
            ["tests", "errors", "security"],
        ),
    ] {
        let p = Profile::load(id).unwrap();
        let files = [file.to_owned()];
        let got = planned(
            &p,
            &files,
            &Ask {
                picks: &[pick],
                ..LIGHT
            },
        );
        for l in roster.iter().chain(&["correctness"]) {
            assert!(has(&got, l), "{id}: {l} in {:?}", got.lenses);
        }
        assert!(got.light_skipped.iter().any(|l| l == pick), "{id}: {got:?}");
    }
}

/// A general light pass over nothing but data: the data rule leaves the always intent lens, which
/// the scout did not pick, so the fallback adds the roster's lenses that read data — security — and
/// the intent lens the light pass first skipped is no longer named skipped.
#[test]
fn a_light_pass_over_only_data_falls_back_to_the_lenses_that_read_it() {
    let p = Profile::load("general").unwrap();
    let files = ["schemas/a.json".to_owned()];
    let got = planned(
        &p,
        &files,
        &Ask {
            picks: &["errors"],
            ..LIGHT
        },
    );
    assert_eq!(got.lenses, ["intent", "security"]);
    assert!(!got.light_skipped.iter().any(|l| l == "intent"), "{got:?}");
    assert_eq!(got.data_skipped, ["errors", "correctness"]);
}

#[test]
fn the_allowed_list_still_cuts_the_light_fallback() {
    let (p, files) = rust_tests();
    let mut got = planned(
        &p,
        &files,
        &Ask {
            picks: &["invariants"],
            ..LIGHT
        },
    );
    let list = Allowed {
        lenses: vec!["rust:tests".into()],
        widened: false,
    };
    cut(&mut got, &list, "rust", &mut Vec::new());
    assert_eq!(got.lenses, ["tests"]);
    let a = got.allowed.unwrap();
    for l in ["correctness", "security", "errors"] {
        assert!(a.cut.iter().any(|x| x == l), "{l}: {a:?}");
    }
}

/// The light fallback leaves out the metrics-or-nothing lenses a plan without a code-metrics index
/// drops, as the plan it falls back from does; with an index it may take them.
#[test]
fn the_light_fallback_takes_no_metrics_lens_without_a_metrics_index() {
    let (p, files) = rust_tests();
    let light = |metrics| {
        planned(
            &p,
            &files,
            &Ask {
                picks: &["invariants"],
                metrics,
                ..LIGHT
            },
        )
    };
    let without = light(false);
    assert!(
        has(&without, "tests"),
        "the fallback still ran: {without:?}"
    );
    assert!(!has(&without, "complexity"), "{without:?}");
    let with = light(true);
    assert!(has(&with, "complexity"), "{with:?}");
}
