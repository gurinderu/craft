//! What a lens and a scout are told of a delta read across a merge (realm @nick/craft, node
//! #923): the synthetic base they diff from, the files conflicted at it, and the seam files with
//! the command that shows the merged side's change of each; a run read whole is told as before.

use serde_json::json;

use super::{LensIn, PromptContext, lens_prompt, scout_prompt};
use crate::git::across::Across;
use crate::plan::Plan;
use crate::profile::Profile;

const REVIEWED: &str = "1111111111111111111111111111111111111111";
const SYNTHETIC: &str = "5555555555555555555555555555555555555555";
const PARENT: &str = "9999999999999999999999999999999999999999";

fn plan() -> Plan {
    serde_json::from_value(json!({
        "sizeBucket": "small", "lenses": ["errors"], "maxRounds": 1, "verifyVotes": 1,
        "isLibrary": false, "securitySensitive": false, "intent": "", "spec": "", "churn": [],
        "repoRules": [], "surfaceDropped": [], "lightSkipped": []
    }))
    .unwrap()
}

fn lens(ctx: &PromptContext) -> String {
    let (p, plan) = (Profile::load("rust").unwrap(), plan());
    let at = LensIn {
        profile: &p,
        lens: "errors",
        plan: &plan,
        pathspec: "'src/util.rs'",
        prior: "none yet",
    };
    lens_prompt(ctx, &at).unwrap()
}

fn across(synthetic: &str) -> PromptContext {
    PromptContext {
        across: Some(Across {
            merge: "7777777777777777777777777777777777777777".into(),
            parent: PARENT.into(),
            synthetic: synthetic.into(),
            conflicted: vec!["src/c.rs".into()],
            seams: vec!["src/util.rs".into()],
            fallback: if synthetic.is_empty() {
                "old".into()
            } else {
                String::new()
            },
            ..Across::default()
        }),
        ..PromptContext::fixture("/work/repo", REVIEWED)
    }
}

#[test]
fn a_lens_diffs_from_the_synthetic_base_and_is_told_its_seams() {
    let got = lens(&across(SYNTHETIC));
    assert!(
        got.contains(&format!(
            "Review with `git diff '{SYNTHETIC}' -- 'src/util.rs'`"
        )),
        "{got}"
    );
    assert!(!got.contains("--merge-base"), "{got}");
    assert!(got.contains(&format!("Diff base: `{SYNTHETIC}` — a synthetic commit craft made: the reviewed `{REVIEWED}` with `{PARENT}` merged in")), "{got}");
    assert!(got.contains("conflict markers at this base, so the branch's resolution of them is part of the change: `src/c.rs`. SEAM FILES"), "{got}");
    assert!(got.contains(&format!("SEAM FILES, changed both by the branch and by the merged `{PARENT}`: `src/util.rs` (`git diff '{REVIEWED}...{PARENT}' -- 'src/util.rs'`). In them")), "{got}");
    assert!(
        got.contains("never judge or report it. Review with `git diff "),
        "{got}"
    );
    assert!(
        !got.contains("report it.."),
        "one period closes the base: {got}"
    );
}

#[test]
fn a_scout_counts_the_delta_from_the_synthetic_base() {
    let p = Profile::load("rust").unwrap();
    let got = scout_prompt(&across(SYNTHETIC), &p, &["src/util.rs".into()], None).unwrap();
    assert!(
        got.contains(&format!("git diff --stat '{SYNTHETIC}' HEAD -- ")),
        "{got}"
    );
    assert!(got.contains(&format!("Diff base: `{SYNTHETIC}`.")), "{got}");
}

#[test]
fn a_delta_that_fell_back_and_a_whole_run_are_told_as_before() {
    let plain = lens(&PromptContext::fixture("/work/repo", REVIEWED));
    assert_eq!(lens(&across("")), plain);
    assert!(
        plain.contains(&format!(
            "Review with `git diff --merge-base '{REVIEWED}' -- 'src/util.rs'`"
        )),
        "{plain}"
    );
}
