use serde_json::json;

use crate::plan::Plan;
use crate::prompts::{PromptContext, ReScope};

/// A plan of `intent`, picking `errors`.
fn plan(intent: &str) -> Plan {
    serde_json::from_value(
        json!({"sizeBucket": "small", "lenses": ["errors"], "maxRounds": 1,
        "verifyVotes": 1, "isLibrary": false, "securitySensitive": false, "intent": intent,
        "spec": "", "churn": [], "repoRules": [], "surfaceDropped": [], "lightSkipped": []}),
    )
    .unwrap()
}

/// A first review's prompt context at craft 1.
fn ctx() -> PromptContext {
    PromptContext {
        repo: "/r".into(),
        base: "origin/main".into(),
        craft_version: Some("1".into()),
        ..PromptContext::default()
    }
}

/// The digest of `lens` of the Rust profile under `c` and `p`.
fn digest(c: &PromptContext, lens: &str, p: &Plan) -> String {
    let rust = crate::profile::Profile::load("rust").unwrap();
    super::brief_digest(c, (&rust, lens), p, "src")
}

/// A change made to a first review's context or plan.
type Change = fn(&mut PromptContext, &mut Plan);

/// A judging lens, whose rendered prompt carries the plan and the re-review framing, and a
/// metrics lens, whose prompt carries neither: an input moves the digest of each it reaches.
const LENSES: [&str; 2] = ["errors", "complexity"];

#[test]
fn the_brief_digest_moves_with_each_input_of_the_lens_prompt() {
    let base = LENSES.map(|l| digest(&ctx(), l, &plan("i")));
    assert!(base.iter().all(|d| d.len() == 64), "{base:?}");
    assert_eq!(
        base,
        LENSES.map(|l| digest(&ctx(), l, &plan("i"))),
        "stable"
    );
    assert_eq!(digest(&ctx(), "no-such-lens", &plan("i")), "");
    assert_ne!(digest(&ctx(), "tests", &plan("i")), base[0], "another lens");
    let every: &[&str] = &LENSES;
    let moved: [(&str, Change, &[&str]); 7] = [
        (
            "craft's version",
            |c, _| c.craft_version = Some("2".into()),
            every,
        ),
        ("strict", |c, _| c.strict = true, every),
        (
            "a rescan's framing",
            |c, _| c.re_review = ReScope::Rescan,
            every,
        ),
        (
            "a fix round's framing",
            |c, _| c.re_review = ReScope::Fixes,
            every,
        ),
        ("intent", |_, p| p.intent = "j".into(), every),
        ("spec", |_, p| p.spec = "s".into(), every),
        (
            "hot files, which only a judging lens's rendered prompt carries",
            |_, p| p.churn = vec!["src/a.rs".into()],
            &["errors"],
        ),
    ];
    for (what, change, lenses) in moved {
        let (mut c, mut p) = (ctx(), plan("i"));
        change(&mut c, &mut p);
        for (lens, was) in LENSES.iter().zip(&base) {
            if lenses.contains(lens) {
                assert_ne!(&digest(&c, lens, &p), was, "{what}: {lens}");
            }
        }
    }
}

#[test]
fn a_judging_lens_is_briefed_by_its_template_and_negative_space_by_its_own() {
    use sha2::{Digest, Sha256};
    let p = crate::profile::Profile::load("general").unwrap();
    let (c, plan) = (ctx(), plan("i"));
    let want = |lens: &str, template: &str| {
        let spec = p.lens(lens).unwrap();
        let t = crate::content::text(template).unwrap();
        let inputs = crate::prompts::briefing(&c, (&p, lens), &plan, "src").unwrap();
        let framing = (false, ReScope::First, "i", "");
        let rubric = p.rubric_of(lens);
        let briefed = json!([t, spec.brief_text().unwrap(), rubric, "1", framing, inputs]);
        let digest = Sha256::digest(briefed.to_string().as_bytes());
        digest
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    };
    let got = |lens: &str| super::brief_digest(&c, (&p, lens), &plan, "src");
    assert_eq!(got("errors"), want("errors", "lens"));
    assert_eq!(
        got("negative-space"),
        want("negative-space", "lens-negative-space")
    );
}
