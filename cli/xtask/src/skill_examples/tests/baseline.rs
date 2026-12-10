use super::super::baseline::{FILE, Signature, load, parse};
use crate::scratch::{dir, put};

fn entry(reason: &str) -> String {
    format!(r#"{{"file": "skills/a.md", "code": "E0308", "line": "x", "reason": "{reason}"}}"#)
}

#[test]
fn reads_each_entrys_signature() {
    let got = parse(&format!(r#"{{"suspects": [{}]}}"#, entry("a crate's bug"))).unwrap();
    let sig = Signature {
        file: "skills/a.md".to_owned(),
        code: "E0308".to_owned(),
        line: "x".to_owned(),
    };
    assert_eq!(
        got.into_iter().collect::<Vec<_>>(),
        std::slice::from_ref(&sig)
    );
    assert_eq!(sig.to_string(), "skills/a.md E0308 at `x`");
}

#[test]
fn refuses_an_entry_without_reason_a_repeat_and_an_unknown_field() {
    let bare = parse(&format!(r#"{{"suspects": [{}]}}"#, entry(" ")));
    assert!(bare.unwrap_err().contains("has no reason"));
    let twice = parse(&format!(
        r#"{{"suspects": [{}, {}]}}"#,
        entry("r"),
        entry("s")
    ));
    assert!(twice.unwrap_err().contains("listed twice"));
    let extra = r#"{"suspects": [], "more": 1}"#;
    assert!(parse(extra).unwrap_err().starts_with(FILE));
    let extra_field =
        r#"{"suspects": [{"file": "f", "code": "c", "line": "l", "reason": "r", "x": 1}]}"#;
    parse(extra_field).unwrap_err();
}

#[test]
fn loads_the_file_under_the_root_and_says_when_it_is_missing() {
    let root = dir();
    assert!(load(root.path()).unwrap_err().starts_with(FILE));
    put(root.path(), FILE, r#"{"suspects": []}"#);
    assert!(load(root.path()).unwrap().is_empty());
}

#[test]
fn the_committed_baseline_reads() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    load(&root).unwrap();
}
