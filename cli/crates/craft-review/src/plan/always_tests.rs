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
