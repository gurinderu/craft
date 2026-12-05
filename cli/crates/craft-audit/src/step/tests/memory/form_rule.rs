//! A broken form rule of the repository through the real memory sift (realm @nick/craft, node
//! #876): settling caps it before memory keeps it, so the kept list, the report, the record and the
//! verdict all read Medium — no report-time cap stands behind them.

use super::*;

/// The sift's judges answered as they come, matching nothing and covering nothing, to its end: the
/// finished step and each phase it stopped at.
fn sift(s: &Scratch, w: &Fake, mut step: Value) -> (Value, Vec<String>) {
    let mut phases = Vec::new();
    while step["done"] != true {
        phases.push(step["phase"].as_str().unwrap().to_owned());
        assert!(phases.len() <= 3, "memory did not finish: {step}");
        for id in ids(&step) {
            let value = if step["phase"] == "match" {
                json!({"verdicts": []})
            } else {
                json!({"verdicts": [{"pair": 0, "covered": false, "violates": false, "why": "another class"}]})
            };
            answer(&s.run, &id, &value);
        }
        step = next(&s.run, w, &Said::default());
    }
    (step, phases)
}

#[test]
fn a_confirmed_form_rule_high_is_kept_reported_and_recorded_at_medium_through_the_memory_sift() {
    let (s, commit) = committed(&["tool.py"]);
    let w = Fake::default();
    let mut rule = record("tool.py", "Medium", &commit);
    rule["kind"] = json!("rule");
    rule["title"] = json!("files stay short");
    let mut a = args(None);
    a.prior_decisions = Some(Ok(json!([rule])));
    let start = open(&s, a, &w);
    let mut long = super::super::finding("High", "tool.py");
    long["harmLevel"] = json!("repo-rule");
    long["repoRule"] = json!({"file": "AGENTS.md", "text": "no file over 150 lines", "form": true});
    lenses(&s, &start, &[long]);
    let pending = next(&s.run, &w, &Said::default());
    let (step, phases) = sift(&s, &w, verify(&s, &w, &pending, false));
    assert!(phases.iter().any(|p| p == "rule"), "{phases:?}");
    let m = state::load(&s.run).unwrap().memory.unwrap();
    assert!(m.complete);
    assert_eq!(m.findings.len(), 1, "{:?}", m.findings);
    assert_eq!(m.findings[0]["severity"], "Medium", "{}", m.findings[0]);
    assert_eq!(m.findings[0]["lensSeverity"], "High", "{}", m.findings[0]);
    let (report, record) = artifacts(&s);
    assert!(
        report.contains("- **Medium** `tool.py:1` — High in tool.py"),
        "{report}"
    );
    assert!(!report.contains("- **High**"), "{report}");
    assert_eq!(record["findings"]["bySeverity"]["High"], 0, "{record}");
    assert_eq!(record["findings"]["bySeverity"]["Medium"], 1, "{record}");
    assert_eq!(step["verdict"], "Warning", "{step}");
    assert_eq!(record["verdict"], "Warning", "{record}");
}
