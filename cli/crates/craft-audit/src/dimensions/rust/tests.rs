#[cfg(unix)]
mod manifests;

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
fn a_double_slash_inside_a_literal_does_not_hide_the_unsafe_after_it() {
    for held in [
        r#"let u = "http://x"; unsafe { g() }"#,
        r#"let u = "a\"//b"; unsafe { g() }"#,
        r"let c = '/'; let d = '/'; unsafe { g() }",
        r##"let r = r#"//"#; unsafe { g() }"##,
        "fn f<'a>(x: &'a u8) { unsafe { g() } } // tail",
    ] {
        assert!(holds_unsafe(held), "{held}");
    }
    for none in [
        r#"let u = "http://x"; // unsafe"#,
        "let c = '/'; // unsafe",
        "/* a */ x // unsafe",
    ] {
        assert!(!holds_unsafe(none), "{none}");
    }
}

#[test]
fn an_audited_rs_file_that_does_not_read_as_text_keeps_miri_selected() {
    use crate::batch::{Batch, Tracked};
    use crate::scout::{Part, Scouted};
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("bad.rs"), [0xff, 0xfe, b'x']).unwrap();
    std::fs::write(d.path().join("ok.rs"), "fn f() {}").unwrap();
    std::fs::write(d.path().join("Cargo.toml"), [0xff, 0xfe]).unwrap();
    let file = |p: &str| Tracked {
        path: p.into(),
        bytes: 1,
    };
    let scout = Scouted {
        parts: vec![Part {
            profile: "rust".into(),
            batches: vec![Batch {
                files: vec![file("bad.rs"), file("ok.rs"), file("Cargo.toml")],
            }],
        }],
        ..Scouted::default()
    };
    let s = super::survey(d.path(), &scout);
    assert_eq!(s.unsafe_files.len(), 1, "{s:?}");
    assert!(s.unsafe_files[0].starts_with("bad.rs "), "{s:?}");
    assert!(s.unsafe_files[0].contains("not read"), "{s:?}");
    assert_eq!(s.published.len(), 1, "{s:?}");
    assert!(s.published[0].starts_with("Cargo.toml (not read"), "{s:?}");
    assert_eq!(s.unneeded("rust-miri"), None);
    assert!(s.facts()[0].1.contains("- bad.rs "), "{:?}", s.facts());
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
fn inherited_publication_uses_the_nearest_workspace_even_outside_the_audited_path() {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(d.path().join("nested/a")).unwrap();
    let member = "[package]\nname = \"a\"\npublish.workspace = true\n[lib]\n";
    let root = d.path().join("Cargo.toml");
    for publish in ["false", "[]", "true", "[\"private\"]"] {
        std::fs::write(&root, format!("[workspace.package]\npublish = {publish}\n")).unwrap();
        assert_eq!(
            published_lib(d.path(), "nested/a/Cargo.toml", member).is_some(),
            matches!(publish, "true" | "[\"private\"]"),
            "{publish}"
        );
    }
    std::fs::write(
        d.path().join("nested/Cargo.toml"),
        "[workspace.package]\npublish = false\n",
    )
    .unwrap();
    assert!(published_lib(d.path(), "nested/a/Cargo.toml", member).is_none());
    let own = member.replace("publish.workspace = true", "publish = true");
    assert!(published_lib(d.path(), "nested/a/Cargo.toml", &own).is_some());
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
