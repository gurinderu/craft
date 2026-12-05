//! A profile's own lenses are checked before any merge, a root profile's as an extending one's.

use serde_json::{Value, json};

use super::super::tests::{base, child, lens, refused};

/// `lists` as the lens lists of a root profile and of one extending `general`, each refused.
fn refused_either_way(lists: &Value) -> [String; 2] {
    let mut root = base("general");
    for (k, v) in lists.as_object().unwrap() {
        root[k] = v.clone();
    }
    let general = base("general");
    let x = child("x", lists);
    [refused("general", &[&root]), refused("x", &[&general, &x])]
}

#[test]
fn a_lens_named_twice_by_one_profile_is_refused() {
    for lists in [
        json!({"lenses": [{"id": "a", "refine": "x-a"}, {"id": "a", "refine": "y-a"}]}),
        json!({"lenses": [lens("d", "x-d"), lens("d", "y-d")]}),
        json!({"lenses": [lens("d", "x-d")], "floorLenses": [lens("d", "y-d")]}),
    ] {
        for why in refused_either_way(&lists) {
            assert!(why.contains("twice"), "{lists}: {why}");
        }
    }
}

#[test]
fn a_replace_that_is_no_boolean_is_refused() {
    for l in [
        json!({"id": "a", "refine": "x-a", "replace": "yes"}),
        json!({"id": "a", "brief": "x-a", "model": "opus", "replace": 1}),
    ] {
        for why in refused_either_way(&json!({"lenses": [l]})) {
            assert!(
                why.contains("\"a\"") && why.contains("replace") && why.contains("true or false"),
                "{why}"
            );
        }
    }
}

#[test]
fn a_lens_naming_no_id_is_refused_as_that_not_as_named_twice() {
    let nameless = json!({"brief": "x", "model": "opus"});
    for lists in [
        json!({"lenses": [nameless, nameless]}),
        json!({"lenses": [lens("d", "x-d")], "floorLenses": [nameless]}),
        json!({"lenses": [{"id": 1, "brief": "x", "model": "opus"}]}),
    ] {
        for why in refused_either_way(&lists) {
            assert!(why.contains("names no id"), "{lists}: {why}");
        }
    }
}
