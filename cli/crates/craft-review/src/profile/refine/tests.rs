use crate::content;
use crate::profile::Profile;

#[test]
fn a_lens_no_profile_refines_carries_its_brief_alone() {
    let general = Profile::load("general").unwrap();
    let money = general.lens("money").unwrap();
    assert!(money.refinements.is_empty());
    assert_eq!(
        money.brief_text().unwrap(),
        content::text("lens-briefs/general-money").unwrap()
    );
}

#[test]
fn a_refined_lens_carries_the_general_brief_whole_then_its_refinement_for_its_files_only() {
    let rust = Profile::rust().unwrap();
    let got = rust.lens("errors").unwrap().brief_text().unwrap();
    let general = content::text("lens-briefs/general-errors").unwrap();
    let own = content::text("lens-briefs/rust-errors").unwrap();
    assert!(got.starts_with(&format!("{general}\n")), "{got}");
    let refinement = got.strip_prefix(&general).unwrap();
    assert!(
        refinement.contains("Rust") && refinement.contains("`*.rs`") && refinement.contains("only"),
        "scoped to its profile's files: {refinement}"
    );
    assert!(refinement.trim_end().ends_with(&own), "{refinement}");
    assert!(!got.contains("{{"), "{got}");
}

#[test]
fn every_refinement_of_every_profile_reads() {
    for p in Profile::all().unwrap() {
        for l in p.lenses.iter().chain(&p.floor_lenses) {
            let got = l.brief_text().unwrap();
            for r in &l.refinements {
                assert!(
                    got.contains(&content::text(&r.brief).unwrap()),
                    "{}:{}",
                    p.id,
                    l.id
                );
            }
        }
    }
}
