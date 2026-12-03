use serde_json::{Value, json};

use super::{OUTSIDE, mark, outside, under};
use crate::report::tests::state;

fn at(file: &str, source: &str) -> Value {
    json!({"severity": "Low", "file": file, "line": 1, "title": "t", "why": "w", "source": source})
}

#[test]
fn a_file_is_under_a_path_when_it_is_that_path_or_inside_the_directory_it_names() {
    assert!(under("crates/x/provision", "crates/x/provision/a.rs"));
    assert!(under("crates/x/provision/", "crates/x/provision/a.rs"));
    assert!(under("crates/x/provision.rs", "crates/x/provision.rs"));
    assert!(!under("crates/x/provision", "crates/x/provision.rs"));
    assert!(!under("crates/x/provision", "crates/x/provisioner/a.rs"));
    assert!(!under("crates/x/provision", "Cargo.toml"));
    assert!(!under("crates/x/provision", "crates/x"));
}

#[test]
fn a_run_given_no_path_or_a_finding_with_no_file_or_one_in_scope_is_not_outside() {
    let mut s = state(&["src/a.rs"]);
    assert_eq!(outside(&s, &at("Cargo.toml", "architecture")), None);
    s.args.paths = vec!["src".into()];
    assert_eq!(outside(&s, &at("src/a.rs", "architecture")), None);
    assert_eq!(outside(&s, &at("", "architecture")), None);
    let mut nameless = at("", "architecture");
    nameless.as_object_mut().unwrap().remove("file");
    assert_eq!(outside(&s, &nameless), None);
    let absolute = format!("{}/src/a.rs", s.cwd.display());
    assert_eq!(outside(&s, &at(&absolute, "architecture")), None);
}

#[test]
fn a_finding_outside_every_path_given_says_why_it_is_reported_by_who_placed_it() {
    let mut s = state(&["src/a.rs"]);
    s.args.paths = vec!["src/provision".into(), "lib".into()];
    let dim = outside(&s, &at("src/provision.rs", "architecture")).unwrap();
    assert_eq!(
        dim,
        "`src/provision.rs` is under none of the paths given (`src/provision`, `lib`); the architecture dimension judges the whole scope and reads past it as context, and placed it there. Kept, verified and counted in the verdict as a finding in scope is."
    );
    let lens = outside(&s, &at("Cargo.toml", "errors")).unwrap();
    assert!(
        lens.contains(
            "; `errors` traced the code it judged past the files it was given, and placed it there."
        ),
        "{lens}"
    );
    let absolute = format!("{}/Cargo.toml", s.cwd.display());
    let named = outside(&s, &at(&absolute, "errors")).unwrap();
    assert!(named.starts_with("`Cargo.toml` is under none"), "{named}");
}

#[test]
fn marking_adds_why_to_the_findings_outside_and_leaves_the_rest_as_they_are() {
    let mut s = state(&["src/a.rs"]);
    s.args.paths = vec!["src".into()];
    let inside = at("src/a.rs", "errors");
    let out = at("Cargo.toml", "architecture");
    let got = mark(&s, vec![inside.clone(), out.clone()]);
    assert_eq!(got[0], inside);
    let mut want = out.clone();
    want[OUTSIDE] = json!(outside(&s, &out).unwrap());
    assert_eq!(got[1], want);
}
