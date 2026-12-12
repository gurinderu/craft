//! A change with no production code and at least one test is read by the `tests` lens, in the full
//! plan and the light pass, in every profile that has one; a test is a file of the profile's part
//! that [`crate::paths::is_test_path`] names (realm @nick/craft, node #881).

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

fn owned(files: &[&str]) -> Vec<String> {
    files.iter().map(|f| (*f).to_owned()).collect()
}

/// `tests` is planned, and not cut, for each of `cases` at both depths.
fn planned_full_and_light(cases: &[(&str, &[&str])]) {
    for (id, files) in cases {
        let p = Profile::load(id).unwrap();
        let files = owned(files);
        for light in [false, true] {
            let got = planned(&p, &files, light);
            assert!(tests(&got), "{id} {files:?} light={light}: {got:?}");
            assert!(!got.light_skipped.iter().any(|l| l == "tests"), "{got:?}");
        }
    }
}

#[test]
fn a_change_of_only_tests_plans_the_tests_lens_full_and_light() {
    planned_full_and_light(&[
        ("rust", &["tests/a.rs"]),
        ("rust", &["src/a_test.rs", "tests/b.rs"]),
        ("general", &["web/app.test.ts"]),
        ("general", &["web/app.spec.ts"]),
        ("general", &["tests/test_app.py"]),
    ]);
}

/// Tests beside docs, configuration, data or a fixture, with no production code, call for `tests`
/// as tests alone do.
#[test]
fn tests_beside_other_non_production_files_plan_the_tests_lens_full_and_light() {
    planned_full_and_light(&[
        ("rust", &["tests/a.rs", "README.md"]),
        ("rust", &["tests/a.rs", "Cargo.toml"]),
        ("rust", &["src/a_test.rs", "docs/guide.md", "Cargo.toml"]),
        ("general", &["web/app.test.ts", "web/schema.json"]),
        ("general", &["web/app.test.ts", "test-data/rows.json"]),
    ]);
}

/// The Rust part the profiles assign a change of a test, a manifest and a doc is no production
/// code, and holds a test.
#[test]
fn an_assigned_rust_part_of_a_test_and_its_manifest_plans_the_tests_lens() {
    let all = Profile::all().unwrap();
    let change = owned(&["tests/a.rs", "Cargo.toml", "README.md"]);
    let parts = crate::coverage::assign(&change, &all, &|_| false);
    let (at, own) = parts
        .iter()
        .find(|(i, _)| all[*i].id == "rust")
        .expect("a Rust part");
    assert_eq!(own, &owned(&["tests/a.rs", "Cargo.toml"]));
    for light in [false, true] {
        assert!(tests(&planned(&all[*at], own, light)), "light={light}");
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

/// A part with no test and no production code — docs, configuration, data — or an empty one calls
/// for no `tests`.
#[test]
fn a_part_with_no_test_and_no_production_code_plans_no_tests_lens() {
    for (id, files) in [
        ("rust", &["README.md"][..]),
        ("rust", &["docs/guide.md", "Cargo.toml"]),
        ("general", &["web/schema.json"]),
        ("general", &[]),
    ] {
        let p = Profile::load(id).unwrap();
        let files = owned(files);
        for light in [false, true] {
            let got = planned(&p, &files, light);
            assert!(!tests(&got), "{id} {files:?} light={light}: {got:?}");
        }
    }
}

/// Tests beside production code keep the lens production code already calls for.
#[test]
fn tests_beside_production_code_plan_the_tests_lens_as_before() {
    planned_full_and_light(&[
        ("rust", &["tests/a.rs", "src/lib.rs"]),
        ("general", &["web/app.test.ts", "web/app.ts"]),
    ]);
}

/// A part of nothing but prose is no production code (realm @nick/craft, node #934): no `tests`
/// is planned for it, so none is held back by name, and `intent` still reads it.
#[test]
fn a_docs_only_general_part_plans_no_tests_lens() {
    let p = Profile::load("general").unwrap();
    let files = owned(&["README.md", "docs/cli.md"]);
    for light in [false, true] {
        let got = planned(&p, &files, light);
        assert!(!tests(&got), "light={light}: {got:?}");
        assert!(!got.data_skipped.iter().any(|l| l == "tests"), "{got:?}");
        assert!(got.lenses.iter().any(|l| l == "intent"), "{got:?}");
    }
}

/// A light pass over prose beside tests keeps `intent`, the one lens of the pass that reads the
/// prose (realm @nick/craft, node #934).
#[test]
fn a_light_pass_over_prose_and_tests_keeps_intent() {
    let p = Profile::load("general").unwrap();
    let got = planned(&p, &owned(&["README.md", "web/app.test.ts"]), true);
    assert!(got.lenses.iter().any(|l| l == "intent"), "{got:?}");
    assert!(tests(&got), "{got:?}");
}

/// A light pass over tests alone, no prose and no production code beside them, cuts `intent`: only
/// prose keeps it in a pass of no production code (realm @nick/craft, node #934). Data is another
/// matter: the data rule puts `intent` back to read it (`gate::data`).
#[test]
fn a_light_pass_over_tests_alone_cuts_intent() {
    for (id, files) in [
        ("general", &["web/app.test.ts"][..]),
        ("general", &["web/app.test.ts", "web/app.spec.ts"]),
        ("rust", &["tests/a.rs"]),
        ("rust", &["src/a_test.rs", "tests/b.rs"]),
    ] {
        let p = Profile::load(id).unwrap();
        let got = planned(&p, &owned(files), true);
        assert!(tests(&got), "{id} {files:?}: {got:?}");
        assert!(
            !got.lenses.iter().any(|l| l == "intent"),
            "{id} {files:?}: {got:?}"
        );
    }
}
