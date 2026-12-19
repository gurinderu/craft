use serde_json::{Value, json};

use super::settled;
use crate::report::verdict;

fn ruled(sev: &str, tier: &str) -> Value {
    let mut f = settled(sev, tier);
    f["harmLevel"] = json!("repo-rule");
    f["repoRule"] = json!({"file": "AGENTS.md", "text": "no function over 60 lines", "form": true});
    f
}

#[test]
fn a_broken_form_rule_alone_never_blocks_an_audit() {
    let v = |f: &[Value]| verdict(f, false, false);
    assert_eq!(v(&[ruled("High", "confirmed")]), "Warning");
    assert_eq!(v(&[ruled("Critical", "confirmed")]), "Warning");
    assert_eq!(v(&[ruled("High", "suspected")]), "Approve");
    let mut reversible = ruled("High", "confirmed");
    reversible["repoRule"] =
        json!({"file": "AGENTS.md", "text": "every migration must be reversible"});
    assert_eq!(
        v(&[reversible]),
        "Block",
        "a rule of what the code must do still blocks"
    );
    let mut outage = settled("High", "confirmed");
    outage["harmLevel"] = json!("outage");
    assert_eq!(v(&[ruled("High", "confirmed"), outage]), "Block");
    assert_eq!(
        verdict(&[ruled("High", "confirmed")], true, false),
        "Warning (INCOMPLETE)"
    );
}

#[test]
fn a_confirmed_broken_form_rule_a_lens_rated_high_settles_the_audit_at_warning() {
    use craft_step::{Model, TaskState};

    use super::{answered, state};
    use crate::kind::AuditKind;
    use crate::plan::jobs;
    use crate::scout::profiles;
    use crate::state::Task;

    let mut s = state(&["a.rs"]);
    let all = jobs(&s.scout, &profiles().unwrap());
    s.tasks = all.iter().map(|j| answered(j, &json!([]))).collect();
    s.tasks[0].answer = Some(json!({"findings": [ruled("High", "")]}));
    let mut verify = Task::new(
        "v".into(),
        "v".into(),
        "p".into(),
        Model::Opus,
        json!({}),
        AuditKind::Verify {
            profile: all[0].profile.clone(),
            findings: vec![0],
        },
    );
    verify.state = TaskState::Answered;
    verify.answer = Some(json!({"verdicts": [{"index": 0, "refuted": false,
        "citedLineMatches": true, "reachable": true, "premiseSupported": true,
        "behaviourIntended": false, "narrowEdgeCase": false, "testStrengthOnly": false, "harmSupported": true,
        "confirmedHarmLevel": "repo-rule", "reason": "r"}]}));
    s.tasks.push(verify);
    let sum = crate::report::summary(&s, &profiles().unwrap());
    assert_eq!(sum.settled[0]["severity"], "Medium", "{}", sum.settled[0]);
    assert_eq!(sum.verdict, "Warning");
}
