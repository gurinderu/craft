use serde_json::{Value, json};

use super::{answered, settled, state};
use crate::plan::jobs;
use crate::report::{markdown, summary, unverified, verdict};
use crate::scope::mark;
use crate::scout::profiles;
use crate::state::AuditState;

fn at(sev: &str, file: &str) -> Value {
    let mut f = settled(sev, "");
    f["file"] = json!(file);
    f["source"] = json!("architecture");
    f
}

/// A run given `src`, every lens answered, the first with `findings`.
fn run(findings: &Value) -> AuditState {
    let mut s = state(&["src/a.rs"]);
    s.args.paths = vec!["src".into()];
    let all = jobs(&s.scout, &profiles().unwrap());
    s.tasks = all.iter().map(|j| answered(j, &json!([]))).collect();
    s.tasks[0].answer = Some(json!({"findings": findings}));
    s
}

#[test]
fn a_finding_outside_the_paths_given_stays_in_the_report_saying_why_it_is_there() {
    let s = run(&json!([
        at("Medium", "Cargo.toml"),
        at("Medium", "src/a.rs")
    ]));
    let sum = summary(&s, &profiles().unwrap());
    assert_eq!(sum.settled.len(), 2);
    assert_eq!(sum.unjudged.len(), 2, "both go to a verifier alike");
    let md = markdown(std::path::Path::new("/r"), &s, &sum, &[], false);
    assert_eq!(
        md.matches("  - Outside the requested scope: ").count(),
        1,
        "{md}"
    );
    assert!(
        md.contains("  - Outside the requested scope: `Cargo.toml` is under none of the paths given (`src`); the architecture dimension"),
        "{md}"
    );
}

#[test]
fn a_low_finding_outside_the_paths_given_is_held_apart_with_its_mark() {
    let s = run(&json!([at("Low", "Cargo.toml")]));
    let sum = summary(&s, &profiles().unwrap());
    assert_eq!(sum.held().len(), 1);
    let list = unverified::list(&sum).unwrap();
    assert!(
        list.contains("  - Outside the requested scope: `Cargo.toml`"),
        "{list}"
    );
}

#[test]
fn the_mark_changes_no_verdict() {
    let mut s = state(&["src/a.rs"]);
    s.args.paths = vec!["src".into()];
    for (sev, want) in [("High", "Block"), ("Medium", "Warning"), ("Low", "Approve")] {
        let mut f = at(sev, "Cargo.toml");
        f["tier"] = json!("confirmed");
        let marked = mark(&s, vec![f.clone()]);
        assert!(marked[0].get(crate::scope::OUTSIDE).is_some());
        assert_eq!(verdict(&marked, false, false), want);
        assert_eq!(verdict(&[f], false, false), want);
    }
}
