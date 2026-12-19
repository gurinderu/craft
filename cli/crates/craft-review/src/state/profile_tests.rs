//! A reopened prior is verified under its own profile while the run has a part of it.

use serde_json::json;

use super::{RunState, STATE_VERSION, finding_profile, own_profile_or_first};

/// A run whose parts are `profiles`, in order.
fn run(profiles: &[&str]) -> RunState {
    let tracks: Vec<_> = profiles
        .iter()
        .map(|p| json!({"profile": p, "files": []}))
        .collect();
    serde_json::from_value(json!({
        "version": STATE_VERSION,
        "context": {"repo": "/r", "base": "origin/main", "spec": "", "craftRoot": null, "craftVersion": null},
        "diff": {"base": "origin/main", "mergeBase": "abc", "head": "def", "dirty": false,
                 "files": [], "stat": "", "log": ""},
        "tracks": tracks, "light": false, "phase": "done", "tasks": [],
        "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
        "findings": [], "settled": [], "notes": [], "notRun": []
    }))
    .unwrap()
}

#[test]
fn a_reopened_prior_is_verified_under_its_own_profile_when_the_run_has_it() {
    let r = run(&["rust", "nix"]);
    let mut f = json!({"file": "a.nix", "profile": "nix"});
    own_profile_or_first(&r, &mut f);
    assert_eq!(finding_profile(&r, &f), "nix");
}

#[test]
fn else_under_the_runs_first_profile_as_one_that_names_none() {
    let r = run(&["rust", "general"]);
    for mut f in [
        json!({"file": "a.nix", "profile": "nix"}),
        json!({"file": "a.nix", "profile": 7}),
        json!({"file": "a.nix"}),
    ] {
        own_profile_or_first(&r, &mut f);
        assert!(f.get("profile").is_none(), "{f}");
        assert_eq!(finding_profile(&r, &f), "rust");
    }
}
