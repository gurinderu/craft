//! The critic names no lens the reviewer's allowed list leaves out, unless the run is
//! `--all-lenses` (realm @nick/craft, node #844).

use serde_json::json;

use super::tests::{plan, run_with};
use super::{candidates, tasks};
use crate::profile::Profile;

fn with_allowed(allowed: serde_json::Value) -> crate::plan::Plan {
    let mut p = plan("large", false, &["errors"], &[]);
    p["signalSkipped"] = json!(["performance"]);
    p["allowed"] = allowed;
    serde_json::from_value(p).unwrap()
}

#[test]
fn a_lens_the_allowed_list_leaves_out_is_no_candidate_for_the_critic() {
    let rust = Profile::rust().unwrap();
    let files = ["src/lib.rs".to_owned()];
    let open = candidates(&rust, &with_allowed(json!(null)), true, &files);
    assert!(open.len() > 2, "{open:?}");
    let listed = json!({"listed": ["errors", "money", "performance"], "cut": ["intent"]});
    let named = candidates(&rust, &with_allowed(listed), true, &files);
    assert_eq!(named, ["money", "performance"]);
    let widened = json!({"listed": ["errors"], "cut": ["money"], "widened": true});
    assert_eq!(
        candidates(&rust, &with_allowed(widened), true, &files),
        open
    );
}

#[test]
fn a_critic_with_no_listed_lens_left_to_name_is_not_asked() {
    let mut p = plan("large", false, &["errors"], &[]);
    p["allowed"] = json!({"listed": ["errors"]});
    let run = run_with(&p);
    assert!(tasks(&run, &[Profile::rust().unwrap()]).unwrap().is_empty());
}

#[test]
fn no_critic_is_asked_of_a_part_the_list_left_with_no_lens() {
    let mut p = plan("large", false, &[], &[]);
    p["allowed"] = json!({"listed": ["money"], "cut": ["errors"], "emptied": true});
    let run = run_with(&p);
    assert!(tasks(&run, &[Profile::rust().unwrap()]).unwrap().is_empty());
}
