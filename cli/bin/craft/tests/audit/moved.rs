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
    assert_eq!(submit(&s, &[])["verdict"], "INCOMPLETE");
    drop(old);
    // The helper's CRAFT_ROOT names the checkout, the installation this invocation runs.
    let second = submit(&s, &["--resume"]);
    assert!(!ids(&second).is_empty(), "{second}");
    let state: Value =
        serde_json::from_str(&std::fs::read_to_string(s.run.join("state.json")).unwrap()).unwrap();
    assert_ne!(state["args"]["craftRoot"], root);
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
