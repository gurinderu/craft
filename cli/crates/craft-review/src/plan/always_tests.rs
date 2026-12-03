//! The correctness lens is always planned for Rust and Nix, as for the general profile: their intent
//! lens leaves wrong computation to it (realm @nick/craft, node #845) — and the reviewer's allowed
//! list still cuts it when it does not name it (node #844).

use serde_json::json;

use super::{PlanInput, plan};
use crate::composition::allow::{Allowed, cut};
use crate::profile::Profile;

fn small(p: &Profile, files: &[String], pick: &str, light: bool) -> super::Plan {
    let scout = json!({"sizeBucket": "small", "lenses": [pick], "securitySensitive": false});
    plan(PlanInput {
        profile: p,
        scout: Some(&scout),
        changed_files: files,
        profile_files: files,
        read_paths: files,
        spec: "feat: x",
        light,
        strict: false,
        metrics: false,
        optional: &[],
        embedded_sql: false,
        design: false,
        signals: Some(&[]),
        changed_lines: None,
        project: &crate::project::properties::NONE,
    })
}

#[test]
fn a_small_plain_rust_or_nix_diff_plans_correctness_the_scout_did_not_pick() {
    for (id, file, pick) in [
        ("rust", "src/lib.rs", "errors"),
        ("nix", "flake.nix", "purity"),
    ] {
        let p = Profile::load(id).unwrap();
        let files = [file.to_owned()];
        for light in [false, true] {
            let got = small(&p, &files, pick, light);
            assert!(!got.security_sensitive, "{id}");
            assert!(
                got.lenses.iter().any(|l| l == "correctness"),
                "{id} light={light}: {:?}",
                got.lenses
            );
        }
    }
}

#[test]
fn the_allowed_list_cuts_the_always_correctness_lens_it_does_not_name() {
    for (id, file, pick) in [
        ("rust", "src/lib.rs", "errors"),
        ("nix", "flake.nix", "purity"),
    ] {
        let p = Profile::load(id).unwrap();
        let files = [file.to_owned()];
        let mut got = small(&p, &files, pick, false);
        let list = Allowed {
            lenses: vec![format!("{id}:intent")],
            widened: false,
        };
        cut(&mut got, &list, id, &mut Vec::new());
        assert_eq!(got.lenses, ["intent"], "{id}");
        let a = got.allowed.unwrap();
        assert!(a.cut.iter().any(|l| l == "correctness"), "{id}: {a:?}");
    }
}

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
        let got = small(&p, &files, pick, true);
        for l in roster.iter().chain(&["correctness"]) {
            assert!(
                got.lenses.iter().any(|x| x == l),
                "{id}: {l} in {:?}",
                got.lenses
            );
        }
        assert!(got.light_skipped.iter().any(|l| l == pick), "{id}: {got:?}");
    }
}

#[test]
fn the_allowed_list_still_cuts_the_light_fallback() {
    let p = Profile::load("rust").unwrap();
    let files = ["tests/a.rs".to_owned()];
    let mut got = small(&p, &files, "invariants", true);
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
    let p = Profile::load("rust").unwrap();
    let files = ["tests/a.rs".to_owned()];
    let scout =
        json!({"sizeBucket": "small", "lenses": ["invariants"], "securitySensitive": false});
    let light = |metrics| {
        plan(PlanInput {
            profile: &p,
            scout: Some(&scout),
            changed_files: &files,
            profile_files: &files,
            read_paths: &files,
            spec: "feat: x",
            light: true,
            strict: false,
            metrics,
            optional: &[],
            embedded_sql: false,
            design: false,
            signals: Some(&[]),
            changed_lines: None,
            project: &crate::project::properties::NONE,
        })
    };
    let without = light(false);
    assert!(
        without.lenses.iter().any(|l| l == "tests"),
        "the fallback still ran: {without:?}"
    );
    assert!(
        !without.lenses.iter().any(|l| l == "complexity"),
        "{without:?}"
    );
    let with = light(true);
    assert!(with.lenses.iter().any(|l| l == "complexity"), "{with:?}");
}
