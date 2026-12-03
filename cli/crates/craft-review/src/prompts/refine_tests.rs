//! A lens prompt carries the general brief and, after it, each refinement for its language's files
//! only (realm @nick/craft, node #845).

use super::{LensIn, PromptContext, lens_prompt};
use crate::content;
use crate::plan::Plan;
use crate::profile::Profile;

fn render(profile: &str, lens: &str) -> String {
    let p = Profile::load(profile).unwrap();
    let plan: Plan = serde_json::from_value(serde_json::json!({
        "sizeBucket": "small", "lenses": [lens], "maxRounds": 1, "verifyVotes": 1,
        "isLibrary": false, "securitySensitive": false, "intent": "", "spec": "", "churn": [],
        "repoRules": [], "surfaceDropped": [], "lightSkipped": []
    }))
    .unwrap();
    let pathspec = p.pathspec(&[]);
    let at = LensIn {
        profile: &p,
        lens,
        plan: &plan,
        pathspec: &pathspec,
        prior: "none yet",
    };
    lens_prompt(&PromptContext::default(), &at).unwrap()
}

fn text(brief: &str) -> String {
    content::text(&format!("lens-briefs/{brief}")).unwrap()
}

#[test]
fn a_refined_lens_carries_the_general_brief_then_its_refinement_for_its_files_only() {
    let got = render("rust", "errors");
    let (general, rust) = (text("general-errors"), text("rust-errors"));
    let (_, after) = got.split_once(&general).unwrap_or_else(|| panic!("{got}"));
    let (between, _) = after.split_once(&rust).unwrap_or_else(|| panic!("{got}"));
    assert!(between.contains("`*.rs`"), "{between}");
}

#[test]
fn a_lens_no_profile_refines_carries_no_refinement() {
    let got = render("general", "money");
    assert!(got.contains(&text("general-money")), "{got}");
    assert!(!got.contains("REFINEMENT"), "{got}");
}

#[test]
fn a_lens_the_language_does_not_refine_carries_the_general_brief_alone_in_its_profile() {
    let got = render("rust", "money");
    assert!(got.contains(&text("general-money")), "{got}");
    assert!(!got.contains("REFINEMENT"), "{got}");
}

#[test]
fn the_general_profiles_lens_of_a_refined_id_carries_no_languages_refinement() {
    let got = render("general", "errors");
    assert!(got.contains(&text("general-errors")), "{got}");
    assert!(
        !got.contains("REFINEMENT") && !got.contains(&text("rust-errors")),
        "{got}"
    );
}

#[test]
fn the_negative_space_lens_carries_its_brief_and_refinement_too() {
    let rust = render("rust", "negative-space");
    assert!(rust.contains(&text("general-negative-space")), "{rust}");
    let nix = render("nix", "negative-space");
    for brief in ["general-negative-space", "nix-negative-space"] {
        assert!(nix.contains(&text(brief)), "{brief}: {nix}");
    }
    assert!(nix.contains("`*.nix`") && !nix.contains("{{"), "{nix}");
}
