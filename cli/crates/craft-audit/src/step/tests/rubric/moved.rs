//! A resume onto a moved installation hands out each pending task's prompt rendered against the
//! new root: a lens's, a dimension's and a verifier's the same prompt, its old root's files named
//! at the new one.

use serde_json::Value;

use super::root::installation;
use super::*;
use crate::dimensions::DimensionSetup;
use crate::step::{StartOptions, start};

/// A run over `tool.py` started on a copy of the installation, its dimensions on.
pub(super) fn opened(s: &crate::step::tests::Scratch, root: &str, w: &Fake) -> Value {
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

/// Each pending task of `step`, by id, with its prompt file's text.
pub(super) fn handed(step: &Value) -> Vec<(String, String)> {
    step["tasks"]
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
        .collect()
}

/// The run's pending tasks resumed onto the checkout's installation, named by its canonical path
/// as the old one is (prompts name a root both as given and canonical): the root, and the step.
pub(super) fn moved(s: &crate::step::tests::Scratch, w: &Fake) -> (String, Value) {
    let new_root = canonical(&args(None).craft_root.unwrap());
    let said = Said {
        resume: true,
        craft_root: Some(&new_root),
        ..Said::default()
    };
    (new_root.clone(), next(&s.run, w, &said))
}

fn canonical(root: &str) -> String {
    let at = std::path::Path::new(root).canonicalize().unwrap();
    at.to_str().unwrap().to_owned()
}

/// `after` hands out the tasks of `before`, in order, each prompt the one it had with the root at
/// `old` replaced by the one at `new` — the same task rendered against the new root — and naming
/// it, never the old.
fn rebound(before: &[(String, String)], after: &[(String, String)], old: &str, new: &str) {
    let ids = |p: &[(String, String)]| p.iter().map(|(id, _)| id.clone()).collect::<Vec<_>>();
    assert_eq!(ids(after), ids(before));
    assert_eq!(
        (canonical(old), canonical(new)),
        (old.to_owned(), new.to_owned())
    );
    for ((id, was), (_, text)) in before.iter().zip(after) {
        assert!(was.contains(old), "{id} named no file of {old}: {was}");
        assert!(!text.contains(old), "{id} names the old root {old}: {text}");
        assert_eq!(*text, was.replace(old, new), "{id} is another prompt");
    }
}

#[test]
fn a_pending_lens_and_dimension_resumed_onto_a_moved_root_name_only_its_files() {
    let s = scratch(&["one.py", "two.py"]);
    let w = Fake::default();
    let (_old, old_root) = installation();
    let before = handed(&opened(&s, &old_root, &w));
    let lenses = before.iter().filter(|(id, _)| id.starts_with("lens-"));
    assert!(lenses.count() > 1, "{before:?}");
    assert!(before.iter().any(|(id, _)| id.starts_with("dimension-")));
    let (new_root, step) = moved(&s, &w);
    rebound(&before, &handed(&step), &old_root, &new_root);
}

#[test]
fn a_pending_verifier_resumed_onto_a_moved_root_names_only_its_files() {
    let s = scratch(&["one.py", "two.py"]);
    let w = Fake::default();
    let (_old, old_root) = installation();
    let step = opened(&s, &old_root, &w);
    let tasks = ids(&step);
    let lens = tasks.iter().find(|i| i.starts_with("lens-")).unwrap();
    let both = [finding("High", "one.py"), finding("High", "two.py")];
    answer(&s.run, lens, &found(&both));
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
    let before = handed(&verify);
    assert_eq!(before.len(), 2, "{before:?}");
    assert!(before.iter().all(|(id, _)| id.starts_with("verify-")));
    let (new_root, step) = moved(&s, &w);
    rebound(&before, &handed(&step), &old_root, &new_root);
}
