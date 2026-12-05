//! A lens of an extending profile refines its base's lens of the same id, or replaces it only when
//! it says so (realm @nick/craft, nodes #552, #845).

use serde_json::{Value, json};

use super::super::tests::{base, child, lens, load, refused};
use crate::agent::Model;
use crate::profile::{Lens, Refinement};

fn refine(id: &str, brief: &str) -> Value {
    json!({"id": id, "refine": brief})
}

fn replace(id: &str, brief: &str) -> Value {
    json!({"id": id, "brief": brief, "model": "opus", "replace": true})
}

fn briefs(lenses: &[Lens]) -> Vec<(String, String)> {
    lenses
        .iter()
        .map(|l| (l.id.clone(), l.brief.clone()))
        .collect()
}

fn refinement(lang: &str, files: &[&str], brief: &str) -> Refinement {
    Refinement {
        lang: lang.to_owned(),
        files: files.iter().map(|&f| f.to_owned()).collect(),
        brief: brief.to_owned(),
    }
}

#[test]
fn a_refining_lens_keeps_the_bases_brief_where_it_stood_and_adds_its_own_for_its_files() {
    let general = base("general");
    let x = child(
        "x",
        &json!({
            "exclude": ["b"], "safetyLens": "c", "securityFloor": ["c"],
            "lenses": [lens("d", "x-d"), refine("a", "x-a")]
        }),
    );
    let p = load("x", &[&general, &x]).unwrap();
    assert_eq!(
        briefs(&p.lenses),
        [("a", "base-a"), ("c", "base-c"), ("d", "x-d")].map(|(i, b)| (i.to_owned(), b.to_owned())),
        "a kept at its place, b excluded, d appended"
    );
    assert_eq!(
        p.lens("a").unwrap().refinements,
        [refinement("Lang", &["*.x"], "x-a")]
    );
    assert!(p.lens("c").unwrap().refinements.is_empty());
    assert!(p.lens("d").unwrap().refinements.is_empty());
}

#[test]
fn a_refined_lens_keeps_the_bases_settings_unless_it_names_its_own_and_null_clears_one() {
    let mut general = base("general");
    general["lenses"][2] = json!({"id": "c", "brief": "base-c", "model": "opus",
        "conditional": true, "signal": "money", "wholeDiff": true, "rounds": 1});
    let kept = child("x", &json!({"lenses": [refine("c", "x-c")]}));
    let c = load("x", &[&general, &kept])
        .unwrap()
        .lens("c")
        .cloned()
        .unwrap();
    assert_eq!(
        (
            c.rounds.map(std::num::NonZeroU32::get),
            c.conditional,
            c.signal.as_deref()
        ),
        (Some(1), true, Some("money")),
        "the base's round limit and gate"
    );
    assert!(c.whole_diff && c.model == Model::Opus);
    let mut own = refine("c", "y-c");
    own["model"] = json!("haiku");
    own["rounds"] = Value::Null;
    let y = child("y", &json!({"lenses": [own]}));
    let c = load("y", &[&general, &y])
        .unwrap()
        .lens("c")
        .cloned()
        .unwrap();
    assert_eq!(
        (c.model, c.rounds, c.conditional, c.brief.as_str()),
        (Model::Haiku, None, true, "base-c"),
        "its own model, no round limit, the rest the base's"
    );
}

#[test]
fn redeclaring_a_bases_lens_without_refine_or_replace_is_refused() {
    let general = base("general");
    for l in [
        lens("a", "x-a"),
        json!({"id": "a", "brief": "x-a", "model": "opus", "replace": false}),
    ] {
        let x = child("x", &json!({"lenses": [l]}));
        let why = refused("x", &[&general, &x]);
        assert!(
            why.contains("\"a\"") && why.contains("refine") && why.contains("replace"),
            "{why}"
        );
    }
}

#[test]
fn a_lens_said_to_replace_takes_the_bases_place_whole() {
    let mut general = base("general");
    general["lenses"][0]["rounds"] = json!(1);
    let x = child("x", &json!({"lenses": [replace("a", "x-a")]}));
    let p = load("x", &[&general, &x]).unwrap();
    let a = &p.lenses[0];
    assert_eq!((a.id.as_str(), a.brief.as_str()), ("a", "x-a"));
    assert_eq!(a.rounds, None, "nothing of the base's kept");
    assert!(a.refinements.is_empty());
}

#[test]
fn refining_or_replacing_a_lens_the_base_lacks_is_refused() {
    let general = base("general");
    for l in [refine("z", "x-z"), replace("z", "x-z")] {
        let x = child("x", &json!({"lenses": [l]}));
        let why = refused("x", &[&general, &x]);
        assert!(why.contains("\"z\"") && why.contains("base lacks"), "{why}");
    }
}

#[test]
fn a_refinement_naming_a_brief_or_replacing_too_is_refused() {
    let general = base("general");
    for (l, named) in [
        (json!({"id": "a", "refine": "x-a", "brief": "y"}), "brief"),
        (
            json!({"id": "a", "refine": "x-a", "replace": true}),
            "replace",
        ),
        (json!({"id": "a", "refine": 1}), "refine"),
    ] {
        let x = child("x", &json!({"lenses": [l]}));
        let why = refused("x", &[&general, &x]);
        assert!(
            why.contains("\"a\"") && why.contains(named),
            "{named}: {why}"
        );
    }
}

#[test]
fn a_metrics_lens_is_never_refined_and_never_flipped() {
    let mut general = base("general");
    general["lenses"][2]["metrics"] = json!(true);
    for l in [refine("c", "x-c"), replace("c", "x-c")] {
        let x = child("x", &json!({"lenses": [l]}));
        let why = refused("x", &[&general, &x]);
        assert!(why.contains("\"c\"") && why.contains("metrics"), "{why}");
    }
    let mut flip = refine("a", "x-a");
    flip["metrics"] = json!(true);
    let x = child("x", &json!({"lenses": [flip]}));
    let why = refused("x", &[&general, &x]);
    assert!(why.contains("\"a\"") && why.contains("metrics"), "{why}");
}

#[test]
fn the_bases_own_rubric_is_kept_by_a_refinement_and_never_dropped() {
    let mut general = base("general");
    general["lenses"][2]["rubric"] = json!("sql-review");
    let x = child("x", &json!({"lenses": [refine("c", "x-c")]}));
    assert_eq!(
        load("x", &[&general, &x]).unwrap().rubric_of("c"),
        "sql-review"
    );
    let mut cleared = refine("c", "x-c");
    cleared["rubric"] = Value::Null;
    for l in [cleared, replace("c", "x-c")] {
        let x = child("x", &json!({"lenses": [l]}));
        let why = refused("x", &[&general, &x]);
        assert!(why.contains("\"c\"") && why.contains("rubric"), "{why}");
    }
}

#[test]
fn a_refinement_applies_to_the_profiles_globs_else_to_what_it_detects() {
    let general = base("general");
    let files = |extra: Value| {
        let x = child("x", &extra);
        load("x", &[&general, &x])
            .unwrap()
            .lens("a")
            .unwrap()
            .refinements[0]
            .files
            .clone()
    };
    let lenses = json!([refine("a", "x-a")]);
    assert_eq!(
        files(json!({"diffGlobs": ["'*.x'", "'x.lock'"], "lenses": lenses})),
        ["*.x", "x.lock"],
        "its diff globs, unquoted"
    );
    assert_eq!(
        files(json!({"detect": {"suffixes": [".x", ".y"], "names": ["X.lock"]}, "lenses": lenses})),
        ["*.x", "*.y", "X.lock"],
        "no globs of its own: what it detects"
    );
    let x = child(
        "x",
        &json!({"detect": {"suffixes": [], "names": []}, "lenses": lenses}),
    );
    let why = refused("x", &[&general, &x]);
    assert!(why.contains("\"a\"") && why.contains("files"), "{why}");
}

#[test]
fn a_floor_lens_is_refined_in_its_own_list_and_never_moved() {
    let general = base("general");
    let x = child(
        "x",
        &json!({"floorLenses": [refine("negative-space", "x-ns")]}),
    );
    let p = load("x", &[&general, &x]).unwrap();
    let ns = p.lens("negative-space").unwrap();
    assert_eq!(ns.brief, "base-ns");
    assert_eq!(ns.refinements, [refinement("Lang", &["*.x"], "x-ns")]);
    assert_eq!(p.floor_lenses.len(), 1);
    let x = child("x", &json!({"lenses": [refine("negative-space", "x-ns")]}));
    let why = refused("x", &[&general, &x]);
    assert!(
        why.contains("negative-space") && why.contains("floorLenses"),
        "{why}"
    );
}

#[test]
fn a_chain_refines_root_first() {
    let general = base("general");
    let mid = child(
        "mid",
        &json!({"diffGlobs": ["'*.m'"], "lenses": [refine("b", "mid-b"), lens("m", "mid-m")]}),
    );
    let leaf = json!({
        "id": "leaf", "lang": "Leaf", "extends": "mid", "detect": {"suffixes": [".l"], "names": []},
        "diffGlobs": [], "exclude": ["c"], "securityFloor": ["b"],
        "lenses": [refine("b", "leaf-b"), refine("m", "leaf-m")]
    });
    let p = load("leaf", &[&general, &mid, &leaf]).unwrap();
    assert_eq!(p.roster(), ["a", "b", "m"]);
    let b = p.lens("b").unwrap();
    assert_eq!(b.brief, "base-b");
    assert_eq!(
        b.refinements,
        [
            refinement("Lang", &["*.m"], "mid-b"),
            refinement("Leaf", &["*.l"], "leaf-b")
        ]
    );
    let m = p.lens("m").unwrap();
    assert_eq!(m.brief, "mid-m");
    assert_eq!(m.refinements, [refinement("Leaf", &["*.l"], "leaf-m")]);
}

#[test]
fn a_replace_drops_the_refinements_a_middle_profile_made() {
    let general = base("general");
    let mid = child(
        "mid",
        &json!({"diffGlobs": ["'*.m'"], "lenses": [refine("b", "mid-b")]}),
    );
    let leaf = json!({
        "id": "leaf", "lang": "Leaf", "extends": "mid", "detect": {"suffixes": [".l"], "names": []},
        "lenses": [replace("b", "leaf-b")]
    });
    let p = load("leaf", &[&general, &mid, &leaf]).unwrap();
    let b = p.lens("b").unwrap();
    assert_eq!(b.brief, "leaf-b");
    assert!(b.refinements.is_empty(), "{:?}", b.refinements);
}

#[test]
fn a_refinement_applies_to_the_globs_its_profile_inherits() {
    let general = base("general");
    let mid = child("mid", &json!({"diffGlobs": ["'*.m'"]}));
    let leaf = json!({
        "id": "leaf", "lang": "Leaf", "extends": "mid", "detect": {"suffixes": [".l"], "names": []},
        "lenses": [refine("a", "leaf-a")]
    });
    let p = load("leaf", &[&general, &mid, &leaf]).unwrap();
    assert_eq!(p.diff_globs, ["'*.m'"], "the globs its lens reads");
    assert_eq!(
        p.lens("a").unwrap().refinements,
        [refinement("Leaf", &["*.m"], "leaf-a")]
    );
}

#[test]
fn each_lens_names_the_profile_that_declared_it_whatever_a_profile_writes() {
    let mut general = base("general");
    general["lenses"][1]["base"] = json!("forged");
    let mut own = lens("d", "x-d");
    own["base"] = json!("general");
    let mut refined = refine("a", "x-a");
    refined["base"] = json!("x");
    let x = child("x", &json!({"lenses": [refined, replace("c", "x-c"), own]}));
    let p = load("x", &[&general, &x]).unwrap();
    let base_of = |id: &str| p.lens(id).unwrap().base.clone();
    assert_eq!(
        base_of("a").as_deref(),
        Some("general"),
        "refined: the base's"
    );
    assert_eq!(
        base_of("b").as_deref(),
        Some("general"),
        "inherited, its forged name ignored"
    );
    assert_eq!(
        base_of("c").as_deref(),
        Some("x"),
        "replaced whole: its own"
    );
    assert_eq!(
        base_of("d").as_deref(),
        Some("x"),
        "its own, though it said general"
    );
    assert_eq!(base_of("negative-space").as_deref(), Some("general"));
    let g = load("general", &[&general]).unwrap();
    assert!(
        g.lenses
            .iter()
            .all(|l| l.base.as_deref() == Some("general"))
    );
}
