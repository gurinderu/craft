//! A resume onto a moved installation hands out each pending task's prompt rendered against the
//! new root: a lens's, a dimension's and a verifier's name none of the old one's files.

use serde_json::Value;

use super::root::installation;
use super::*;
use crate::dimensions::DimensionSetup;
use crate::step::{StartOptions, start};

/// A run over `tool.py` started on a copy of the installation, its dimensions on.
fn opened(s: &crate::step::tests::Scratch, root: &str, w: &Fake) -> Value {
    let mut a = args(None);
    a.craft_root = Some(root.to_owned());
    let opts = StartOptions {
        cwd: s.repo.clone(),
        run_dir: s.run.clone(),
        args: a,
        gate: None,
        dimensions: Some(DimensionSetup::default()),
    };
    start(&opts, w).unwrap()
}

/// The pending tasks resumed onto the checkout's installation: each handed out task's prompt file,
/// by id.
fn moved(s: &crate::step::tests::Scratch, w: &Fake) -> (String, Vec<(String, String)>) {
    let new_root = args(None).craft_root.unwrap();
    let said = Said {
        resume: true,
        craft_root: Some(&new_root),
        ..Said::default()
    };
    let again = next(&s.run, w, &said);
    let prompts = again["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| {
            let file = t["promptFile"].as_str().unwrap();
            (
                t["id"].as_str().unwrap().to_owned(),
                std::fs::read_to_string(file).unwrap(),
            )
        })
        .collect();
    (new_root, prompts)
}

/// Each of `prompts` names files of the installation at `new` and none of the one at `old`.
fn names_only(prompts: &[(String, String)], old: &str, new: &str) {
    let canonical = std::path::Path::new(new).canonicalize().unwrap();
    let new = canonical.to_str().unwrap();
    for (id, text) in prompts {
        assert!(!text.contains(old), "{id} names the old root {old}: {text}");
        assert!(text.contains(new), "{id} names no file of {new}: {text}");
    }
}

#[test]
fn a_pending_lens_and_dimension_resumed_onto_a_moved_root_name_only_its_files() {
    let s = scratch(&["tool.py"]);
    let w = Fake::default();
    let (_old, old_root) = installation();
    let step = opened(&s, &old_root, &w);
    let first = std::fs::read_to_string(step["tasks"][0]["promptFile"].as_str().unwrap()).unwrap();
    assert!(first.contains(&old_root), "{first}");
    let (new_root, prompts) = moved(&s, &w);
    assert!(prompts.iter().any(|(id, _)| id.starts_with("lens-")));
    assert!(prompts.iter().any(|(id, _)| id.starts_with("dimension-")));
    names_only(&prompts, &old_root, &new_root);
}

#[test]
fn a_pending_verifier_resumed_onto_a_moved_root_names_only_its_files() {
    let s = scratch(&["tool.py"]);
    let w = Fake::default();
    let (_old, old_root) = installation();
    let step = opened(&s, &old_root, &w);
    let tasks = ids(&step);
    let lens = tasks.iter().find(|i| i.starts_with("lens-")).unwrap();
    answer(&s.run, lens, &found(&[finding("High", "tool.py")]));
    for id in tasks.iter().filter(|i| *i != lens) {
        let a = if id.starts_with("dimension-") {
            serde_json::json!({"lens": "d", "findings": [], "evidence": "Evidence: read"})
        } else {
            found(&[])
        };
        answer(&s.run, id, &a);
    }
    let verify = next(&s.run, &w, &Said::default());
    assert_eq!(verify["phase"], "verify", "{verify}");
    let (new_root, prompts) = moved(&s, &w);
    assert_eq!(prompts.len(), 1, "{prompts:?}");
    names_only(&prompts, &old_root, &new_root);
}
