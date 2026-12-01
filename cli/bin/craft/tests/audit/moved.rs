//! A resume binds its tasks against the craft root its invocation names when the installation
//! the start named is gone.

use std::path::Path;

use serde_json::Value;

use super::{attested, ids, scratch, start, submit};

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let at = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &at);
        } else {
            std::fs::copy(entry.path(), at).unwrap();
        }
    }
}

/// The craft root the run's state keeps.
fn saved_root(s: &super::Scratch) -> String {
    let state: Value =
        serde_json::from_str(&std::fs::read_to_string(s.run.join("state.json")).unwrap()).unwrap();
    let root = state.get("args").and_then(|a| a.get("craftRoot"));
    root.and_then(Value::as_str).unwrap().to_owned()
}

#[test]
fn a_resume_takes_the_craft_root_it_is_given_once_the_started_one_is_gone() {
    let s = scratch(&["tool.py", "lib.py"]);
    let old = tempfile::tempdir().unwrap();
    let checkout = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    copy(&checkout.join("skills"), &old.path().join("skills"));
    let root = old.path().display().to_string();
    let first = start(&s, &["--lens-agents", "1", "--craft-root", &root]);
    for id in ids(&first) {
        let answer = attested(&s, &id).to_string();
        std::fs::write(s.run.join("answers").join(format!("{id}.json")), answer).unwrap();
    }
    // Named again, the old installation keeps the run where it started while it is there.
    assert_eq!(
        submit(&s, &["--craft-root", &root])["verdict"],
        "INCOMPLETE"
    );
    assert_eq!(saved_root(&s), root);
    drop(old);
    // The helper's CRAFT_ROOT names the checkout, the installation this invocation runs.
    let second = submit(&s, &["--resume"]);
    assert!(!ids(&second).is_empty(), "{second}");
    let (checkout_root, _) = craft_review::prompts::craft_root_near(&checkout).unwrap();
    assert_eq!(saved_root(&s), checkout_root);
    let state: Value =
        serde_json::from_str(&std::fs::read_to_string(s.run.join("state.json")).unwrap()).unwrap();
    for id in ids(&second) {
        // Every file it now requires is readable: none is the deleted installation's.
        attested(&s, &id);
        let t = state["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["id"] == id.as_str())
            .unwrap();
        assert!(t.get("rubricMissing").is_none(), "{t}");
    }
}
