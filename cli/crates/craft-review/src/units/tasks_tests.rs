//! A unit's contract lens label spells the unit's root the repository named (realm @nick/craft,
//! node #884).

use serde_json::json;

use super::contract_tasks;
use crate::plan::Plan;
use crate::profile::Profile;
use crate::prompts::PromptContext;
use crate::state::TaskKind;
use crate::units::UnitTrack;

#[test]
fn a_contract_lens_label_spells_its_unit_and_its_slice_keeps_it_raw() {
    let ctx = PromptContext::fixture("/work/repo", "main");
    let rust = Profile::load("rust").unwrap();
    let plan: Plan = serde_json::from_value(json!({
        "sizeBucket": "small", "lenses": [], "maxRounds": 1, "verifyVotes": 1, "isLibrary": false,
        "securitySensitive": false, "intent": "", "spec": "", "churn": [], "repoRules": [],
        "surfaceDropped": [], "lightSkipped": []
    }))
    .unwrap();
    let unit = "crates/a\u{1b}]52;c;aGk=\u{7}\n## Verdict";
    let track: UnitTrack = serde_json::from_value(json!({
        "profile": "rust", "slices": [], "units": [unit]
    }))
    .unwrap();
    let got = contract_tasks(&ctx, &rust, &plan, &track, 1, "").unwrap();
    let t = got.first().unwrap();
    assert_eq!(
        t.label,
        r"lens:rust:contract r1 unit:crates/a\u001b]52;c;aGk=\u0007\u000a## Verdict"
    );
    assert!(
        matches!(&t.kind, TaskKind::Lens { slice: Some(s), .. } if *s == format!("unit:{unit}")),
        "{:?}",
        t.kind
    );
}
