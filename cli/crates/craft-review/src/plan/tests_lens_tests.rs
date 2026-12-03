//! A change of only tests is read by the `tests` lens, in the full plan and the light pass, in every
//! profile that has one; "only tests" is every file of the profile's part a test by
//! [`crate::paths::is_test_path`] (realm @nick/craft, node #881).

use serde_json::json;

use super::{Plan, PlanInput, plan};
use crate::profile::Profile;

fn planned(p: &Profile, files: &[String], light: bool) -> Plan {
    let scout =
        json!({"sizeBucket": "small", "lenses": ["correctness"], "securitySensitive": false});
    plan(PlanInput {
        profile: p,
        scout: Some(&scout),
        changed_files: files,
        profile_files: files,
        read_paths: files,
        spec: "test: x",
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

fn tests(got: &Plan) -> bool {
    got.lenses.iter().any(|l| l == "tests")
}

#[test]
fn a_change_of_only_tests_plans_the_tests_lens_full_and_light() {
    for (id, files) in [
        ("rust", &["tests/a.rs"][..]),
        ("rust", &["src/a_test.rs", "tests/b.rs"]),
        ("general", &["web/app.test.ts"]),
        ("general", &["web/app.spec.ts"]),
        ("general", &["tests/test_app.py"]),
    ] {
        let p = Profile::load(id).unwrap();
        let files: Vec<String> = files.iter().map(|f| (*f).to_owned()).collect();
        for light in [false, true] {
            let got = planned(&p, &files, light);
            assert!(tests(&got), "{id} {files:?} light={light}: {got:?}");
            assert!(!got.light_skipped.iter().any(|l| l == "tests"), "{got:?}");
        }
    }
}

/// The light pass keeps `tests` on a change of only tests even where it reads the whole diff: the
/// change calls for it.
#[test]
fn a_whole_diff_tests_lens_stays_in_a_light_pass_over_only_tests() {
    let mut p = Profile::load("general").unwrap();
    for l in p.lenses.iter_mut().filter(|l| l.id == "tests") {
        l.whole_diff = true;
    }
    let files = ["web/app.test.ts".to_owned()];
    let got = planned(&p, &files, true);
    assert!(tests(&got), "{got:?}");
    let source = ["web/app.ts".to_owned()];
    assert!(tests(&planned(&p, &source, true)));
}

#[test]
fn a_profile_without_a_tests_lens_plans_none_for_its_tests() {
    for (id, file) in [("nix", "tests/a.nix"), ("sql", "tests/a.sql")] {
        let p = Profile::load(id).unwrap();
        assert!(!p.offers("tests"), "{id}");
        let files = [file.to_owned()];
        for light in [false, true] {
            assert!(!tests(&planned(&p, &files, light)), "{id}");
        }
    }
}

/// A test beside a data file is no change of only tests, nor of production code; and an empty part
/// is no change of only tests.
#[test]
fn a_test_beside_data_or_an_empty_part_is_no_change_of_only_tests() {
    let p = Profile::load("general").unwrap();
    let beside = ["web/app.test.ts".to_owned(), "web/schema.json".to_owned()];
    let got = planned(&p, &beside, false);
    assert!(!tests(&got), "{got:?}");
    assert!(!tests(&planned(&p, &[], false)));
}
