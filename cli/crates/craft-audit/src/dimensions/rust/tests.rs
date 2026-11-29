use super::{Survey, holds_unsafe, published_lib};

#[test]
fn unsafe_is_the_word_outside_a_line_comment_never_part_of_a_name() {
    assert!(holds_unsafe("fn f() { unsafe { g() } }"));
    assert!(holds_unsafe("pub unsafe fn f();"));
    for none in [
        "// unsafe here",
        "fn unsafe_ish() {}",
        "let not_unsafe = 1;",
        "x // unsafe",
    ] {
        assert!(!holds_unsafe(none), "{none}");
    }
}

#[test]
fn a_library_meant_for_publishing_is_one_whose_package_publishes_and_has_a_lib() {
    let d = tempfile::tempdir().unwrap();
    let at = |rel: &str| {
        let p = d.path().join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, "").unwrap();
    };
    at("a/src/lib.rs");
    let lib = |path: &str, text: &str| published_lib(d.path(), path, text);
    assert_eq!(
        lib("a/Cargo.toml", "[package]\nname = \"a\"\n").as_deref(),
        Some("a (a/Cargo.toml)")
    );
    assert_eq!(
        lib("b/Cargo.toml", "[package]\nname = \"b\"\n[lib]\n").as_deref(),
        Some("b (b/Cargo.toml)")
    );
    let inherited = "[package]\nname = \"a\"\npublish.workspace = true\n";
    assert!(
        lib("a/Cargo.toml", inherited).is_some(),
        "inherited counts as meant for it"
    );
    let registries = "[package]\nname = \"a\"\npublish = [\"mine\"]\n";
    assert!(lib("a/Cargo.toml", registries).is_some());
    for none in [
        "[package]\nname = \"a\"\npublish = false\n",
        "[package]\nname = \"a\"\npublish = []\n",
        "[workspace]\nmembers = [\"a\"]\n",
        "not toml [",
    ] {
        assert_eq!(lib("a/Cargo.toml", none), None, "{none}");
    }
    assert_eq!(
        lib("c/Cargo.toml", "[package]\nname = \"c\"\n"),
        None,
        "a binary only: no lib"
    );
}

#[test]
fn miri_and_semver_are_selected_only_when_the_track_needs_them() {
    let empty = Survey::default();
    let (on, off) = empty.select();
    assert!(!on.contains(&"rust-miri".to_owned()) && !on.contains(&"rust-semver".to_owned()));
    let names: Vec<&str> = off.iter().map(|u| u.name.as_str()).collect();
    assert_eq!(names, ["rust-miri", "rust-semver"]);
    assert!(empty.facts().is_empty());
    let full = Survey {
        unsafe_files: vec!["src/a.rs".into()],
        published: vec!["a (Cargo.toml)".into()],
    };
    let (on, off) = full.select();
    assert_eq!(on.len(), crate::dimensions::RUST.len());
    assert!(off.is_empty());
    let facts = full.facts();
    assert_eq!(facts[0].0, "rust-miri");
    assert!(facts[0].1.contains("- src/a.rs"));
    assert!(facts[1].1.contains("- a (Cargo.toml)"));
}
