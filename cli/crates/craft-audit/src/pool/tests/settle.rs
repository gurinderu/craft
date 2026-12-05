use craft_review::settle::Tier;
use craft_step::TaskState;
use serde_json::json;

use super::{finding, pooled, task, verify, vote};
use crate::pool::{Pooled, settle};
use crate::state::Task;

#[test]
fn each_finding_settles_by_its_verifiers_vote_or_says_why_none_judged_it() {
    let p = vec![
        pooled("rust", "High"),
        pooled("rust", "Medium"),
        pooled("rust", "Medium"),
        pooled("rust", "Low"),
        pooled("rust", "High"),
    ];
    let tasks = [
        task(
            verify(vec![0]),
            TaskState::Answered,
            Some(json!({"verdicts": [vote(0, false)]})),
        ),
        task(
            verify(vec![1, 2]),
            TaskState::Answered,
            Some(json!({"verdicts": [vote(1, false), vote(0, true)]})),
        ),
        task(verify(vec![4]), TaskState::Failed, None),
    ];
    let tiers: Vec<Tier> = settle(&p, &tasks).iter().map(Tier::of).collect();
    assert_eq!(
        tiers,
        [
            Tier::Confirmed,
            Tier::Refuted,
            Tier::Confirmed,
            Tier::Unverified,
            Tier::Unverified
        ]
    );
    let why = |i: usize| settle(&p, &tasks)[i]["why"].as_str().unwrap().to_owned();
    assert!(
        why(3).contains("verifies only Medium and above"),
        "{}",
        why(3)
    );
    assert!(why(4).contains("returned no verdict for it"), "{}", why(4));
    assert!(
        settle(&p, &[])[0]["why"]
            .as_str()
            .unwrap()
            .contains("no verifier was handed it")
    );
}

#[test]
fn a_kept_answer_missing_a_findings_verdict_leaves_it_unverified_never_suspected() {
    let p = vec![pooled("rust", "Medium"), pooled("rust", "Medium")];
    let partial = [task(
        verify(vec![0, 1]),
        TaskState::Answered,
        Some(json!({"verdicts": [vote(0, false)]})),
    )];
    let tiers: Vec<Tier> = settle(&p, &partial).iter().map(Tier::of).collect();
    assert_eq!(tiers, [Tier::Confirmed, Tier::Unverified]);
}

#[test]
fn a_severity_rests_on_its_harm_alone_capped_to_what_its_level_allows() {
    let mut f = finding("High");
    f["harmLevel"] = json!("text");
    let p = [Pooled {
        profile: "rust".into(),
        finding: f,
        superseded: false,
    }];
    let tasks = [task(
        verify(vec![0]),
        TaskState::Answered,
        Some(json!({"verdicts": [vote(0, false)]})),
    )];
    let got = &settle(&p, &tasks)[0];
    assert_eq!(got["severity"], "Low", "{got}");
}

/// A finding citing the repository rule it breaks, its lens rating it `sev`.
fn ruled(sev: &str) -> Pooled {
    let mut f = finding(sev);
    f["harmLevel"] = json!("repo-rule");
    f["repoRule"] = json!({"file": "AGENTS.md", "text": "no file over 150 lines", "form": true});
    Pooled {
        profile: "rust".into(),
        finding: f,
        superseded: false,
    }
}

fn confirmed_as(level: &str) -> Task {
    let mut v = vote(0, false);
    v["confirmedHarmLevel"] = json!(level);
    task(
        verify(vec![0]),
        TaskState::Answered,
        Some(json!({"verdicts": [v]})),
    )
}

#[test]
fn a_confirmed_broken_repository_rule_settles_at_medium_however_its_lens_rated_it() {
    let got = &settle(&[ruled("High")], &[confirmed_as("repo-rule")])[0];
    assert_eq!(got["severity"], "Medium", "{got}");
    assert_eq!(got["lensSeverity"], "High", "{got}");
    assert_eq!(Tier::of(got), Tier::Confirmed);
    assert!(
        got["why"]
            .as_str()
            .unwrap()
            .contains("lowered to Medium from High"),
        "{got}"
    );
}

#[test]
fn a_verified_repository_rule_harm_raises_nothing_past_medium_in_an_audit() {
    let got = &settle(&[ruled("Medium")], &[confirmed_as("repo-rule")])[0];
    assert_eq!(got["severity"], "Medium", "{got}");
    assert_eq!(got["harmVerified"], "repo-rule", "{got}");
    assert!(got.get("lensSeverity").is_none(), "{got}");
}

#[test]
fn a_confirmed_high_of_another_must_fix_harm_stays_high() {
    let mut f = ruled("High");
    f.finding["harmLevel"] = json!("security");
    let got = &settle(&[f], &[confirmed_as("security")])[0];
    assert_eq!(got["severity"], "High", "{got}");
}

#[test]
fn a_confirmed_high_breaking_a_rule_of_what_the_code_must_do_stays_high() {
    let mut f = ruled("High");
    f.finding["repoRule"] =
        json!({"file": "AGENTS.md", "text": "every migration must be reversible"});
    let got = &settle(&[f], &[confirmed_as("repo-rule")])[0];
    assert_eq!(got["severity"], "High", "{got}");
}
