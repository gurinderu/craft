//! A finding of a profile this craft no longer ships, through a run whose memory sift completes:
//! still named unverifiable from memory's list, so it holds an Approve at Warning (realm
//! @nick/craft, #714).

use super::*;

#[test]
fn an_unverifiable_finding_memory_kept_holds_an_approve_at_warning() {
    let (s, commit) = committed(&["tool.py"]);
    let w = Fake::default();
    let mut a = args(None);
    a.prior_decisions = Some(Ok(json!([record("other.py", "Medium", &commit)])));
    let start = open(&s, a, &w);
    let mut saved = state::load(&s.run).unwrap();
    let mut seed = finding("High", "tool.py");
    seed["profile"] = json!("retired");
    seed["source"] = json!("an old craft's gate");
    saved.seeds.push(seed);
    state::save(&s.run, &saved).unwrap();
    clean(&s.run, &start);
    let done = judges(&s, &w, next(&s.run, &w, &Said::default()));
    let m = state::load(&s.run).unwrap().memory.unwrap();
    assert!(m.complete, "{done}");
    assert!(m.inner.set_aside.is_empty(), "{done}");
    assert_eq!(done["unverifiable"], 1, "{done}");
    assert_eq!(done["verdict"], "Warning", "{done}");
    let (report, record) = artifacts(&s);
    assert!(report.contains("- Unverifiable: 1 finding(s)"), "{report}");
    let not_run = record["notRun"].to_string();
    assert!(
        not_run.contains("\"audit:unverifiable-findings:1\""),
        "{not_run}"
    );
}
