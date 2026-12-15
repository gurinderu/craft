//! What the scout is told the engine adds on its own matches what the plan adds: every profile's
//! always lenses, and `maintainability` in strict mode.

use crate::content;
use crate::profile::Profile;

#[test]
fn every_profiles_scout_rules_name_each_lens_the_engine_always_adds() {
    for p in Profile::all().unwrap() {
        let rules = content::text(&p.scout_rules).unwrap();
        for l in &p.always_lenses {
            assert!(
                rules.contains(&format!("'{l}'")),
                "{}: its scout rules do not say '{l}' is added by the engine: {rules}",
                p.id
            );
        }
    }
}

#[test]
fn the_strict_line_says_the_engine_adds_maintainability_and_asks_no_pick() {
    let line = content::text("scout-strict").unwrap();
    assert!(
        line.contains("the engine adds 'maintainability' to this review itself"),
        "{line}"
    );
    assert!(
        line.contains("do not count it toward your choices"),
        "{line}"
    );
    assert!(!line.contains("include"), "{line}");
}
