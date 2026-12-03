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
        "`src/provision.rs` is under none of the paths given (`src/provision`, `lib`); the architecture dimension judges the whole scope and reads past it as context, and placed it there. Kept and judged as a finding in scope is: Medium and above verified, all counted in the verdict as usual."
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

#[test]
fn a_file_named_with_a_leading_dot_or_backslashes_is_read_as_its_repository_path() {
    let mut s = state(&["src/a.rs"]);
    s.args.paths = vec!["src".into()];
    for named in ["./src/a.rs", "././src/a.rs", "src\\a.rs", ".\\src\\a.rs"] {
        assert_eq!(outside(&s, &at(named, "errors")), None, "{named}");
    }
    let why = outside(&s, &at(".\\lib\\b.rs", "errors")).unwrap();
    assert!(why.starts_with("`lib/b.rs` is under none"), "{why}");
}

#[cfg(unix)]
#[test]
fn an_absolute_file_under_a_root_reached_through_a_symlink_is_in_scope_and_no_file_is_opened() {
    let dir = tempfile::tempdir().unwrap();
    let real = dir.path().join("real");
    std::fs::create_dir_all(real.join("src")).unwrap();
    std::fs::write(real.join("src/a.rs"), "").unwrap();
    let link = dir.path().join("link");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let real = real.canonicalize().unwrap();
    let mut s = state(&["src/a.rs"]);
    s.args.paths = vec!["src".into()];
    let named = |p: &std::path::Path| at(&p.join("src/a.rs").display().to_string(), "errors");
    // The run's root as reached through the link: a file named under either is in scope.
    s.cwd = link.clone();
    assert_eq!(outside(&s, &named(&real)), None);
    assert_eq!(outside(&s, &named(&link)), None);
    // The run's root resolved: a file named through the link is not opened to find it is the
    // same one, so it reads as outside.
    s.cwd = real;
    let why = outside(&s, &named(&link)).unwrap();
    assert!(
        why.starts_with(&format!("`{}/src/a.rs`", link.display())),
        "{why}"
    );
}

#[test]
fn a_path_given_with_a_leading_dot_a_trailing_slash_or_backslashes_scopes_as_written_plainly() {
    for path in ["src", "./src", "src/", "././src//", ".\\src\\"] {
        assert!(under(path, "src/a.rs"), "{path}");
        assert!(under(path, "src"), "{path}");
        assert!(!under(path, "lib/b.rs"), "{path}");
        assert!(!under(path, "srcx/a.rs"), "{path}");
    }
    for root in [".", "./", ""] {
        assert!(under(root, "lib/b.rs"), "{root:?} is the whole repository");
    }
    let mut s = state(&["src/a.rs"]);
    s.args.paths = vec!["./src/".into()];
    assert_eq!(outside(&s, &at("src/a.rs", "errors")), None);
    assert!(outside(&s, &at("lib/b.rs", "errors")).is_some());
    s.args.paths = vec![".".into()];
    assert_eq!(outside(&s, &at("lib/b.rs", "errors")), None);
}

#[test]
fn a_dot_dot_in_a_findings_file_is_resolved_before_the_check() {
    let mut s = state(&["src/a.rs"]);
    s.args.paths = vec!["src".into()];
    assert_eq!(outside(&s, &at("src/x/../a.rs", "errors")), None);
    assert_eq!(outside(&s, &at("src/./x/a.rs", "errors")), None);
    for (named, read) in [
        ("src/../lib/b.rs", "lib/b.rs"),
        ("/r/src/../lib/b.rs", "lib/b.rs"),
        ("src/../../up.rs", "../up.rs"),
        ("/r/../../etc/x", "/etc/x"),
    ] {
        let why = outside(&s, &at(named, "errors")).unwrap();
        assert!(
            why.starts_with(&format!("`{read}` is under none")),
            "{named}: {why}"
        );
    }
}

#[test]
fn a_network_path_is_read_as_written_never_opened() {
    let mut s = state(&["src/a.rs"]);
    s.args.paths = vec!["src".into()];
    let why = outside(&s, &at("\\\\host\\share\\src\\a.rs", "errors")).unwrap();
    assert!(
        why.starts_with("`/host/share/src/a.rs` is under none"),
        "{why}"
    );
}
