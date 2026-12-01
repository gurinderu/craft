use super::*;

#[test]
fn recalled_and_passed_records_sift_verified_findings_and_report_the_same_outcome_as_the_record() {
    let files = ["rejected.py", "deferred.py", "high.py", "ruled.py"];
    let (s, commit) = committed(&files);
    let w = Fake::default();
    let mut deferred = record(files[1], "Medium", &commit);
    deferred["kind"] = json!("question");
    deferred["deferred"] = json!(true);
    let mut rule = record(files[3], "Medium", &commit);
    rule["kind"] = json!("rule");
    rule["title"] = json!("this class is accepted");
    let mut a = recalling();
    a.prior_decisions = Some(Ok(json!([record(files[2], "High", &commit), rule])));
    let start = open(&s, a, &w);
    recall_answer(
        &s,
        &start,
        &recalled(&[record(files[0], "Medium", &commit), deferred]),
    );
    let findings: Vec<_> = files
        .iter()
        .map(|f| finding(if *f == "high.py" { "High" } else { "Medium" }, f))
        .collect();
    lenses(&s, &start, &findings);
    let pending = next(&s.run, &w, &Said::default());
    assert!(
        state::load(&s.run)
            .unwrap()
            .memory
            .unwrap()
            .inner
            .set_aside
            .is_empty(),
        "memory must wait for verification"
    );
    let matched = verify(&s, &w, &pending, false);
    assert_eq!(matched["phase"], "match");
    let done = judges(&s, &w, matched);
    let (report, record) = artifacts(&s);
    assert_eq!(done["verdict"], "Approve", "{report}\n{record}");
    for section in [
        "## Rejected before",
        "## Known and deferred",
        "## High rejected by a human",
        "## Covered by project rules",
        "## Memory",
    ] {
        assert!(report.contains(section), "{section}: {report}");
    }
    assert_eq!(record["findings"]["total"], 0);
    assert_eq!(record["audit"]["decisions"]["applied"], 4);
    assert_eq!(record["audit"]["decisions"]["deferred"], 1);
    assert_eq!(record["audit"]["decisions"]["covered"], 1);
    assert_eq!(record["memory"]["passed"], 2);
    assert_eq!(w.calls.borrow()[0]["record"]["audit"], record["audit"]);
}

#[test]
fn agent_high_critical_and_changed_scope_are_raised_normally() {
    for (severity, by, changed, why) in [
        ("High", "agent", false, "only by a human"),
        ("Critical", "human", false, "never set aside"),
        ("Medium", "human", true, "changed since"),
    ] {
        let (s, commit) = committed(&["tool.py"]);
        let w = Fake::default();
        let mut prior = record("tool.py", severity, &commit);
        prior["decidedBy"] = json!(by);
        let mut a = args(None);
        a.prior_decisions = Some(Ok(json!([prior])));
        if changed {
            std::fs::write(s.repo.join("tool.py"), "x = 2\n").unwrap();
        }
        let start = open(&s, a, &w);
        assert!(
            !start["tasks"]
                .as_array()
                .unwrap()
                .iter()
                .any(|t| t["kind"] == "recall")
        );
        lenses(&s, &start, &[finding(severity, "tool.py")]);
        let pending = next(&s.run, &w, &Said::default());
        let matched = verify(&s, &w, &pending, false);
        judges(&s, &w, matched);
        let (report, record) = artifacts(&s);
        assert!(report.contains(why), "{report}");
        assert_eq!(record["audit"]["decisions"]["applied"], 0);
        assert_eq!(record["audit"]["decisions"]["reraised"], 1);
        assert_eq!(record["findings"]["total"], 1);
    }
}

#[test]
fn refuted_findings_do_not_go_to_memory_and_keep_their_tier() {
    let (s, commit) = committed(&["tool.py"]);
    let w = Fake::default();
    let mut a = args(None);
    a.prior_decisions = Some(Ok(json!([record("tool.py", "Medium", &commit)])));
    let start = open(&s, a, &w);
    lenses(&s, &start, &[finding("Medium", "tool.py")]);
    let pending = next(&s.run, &w, &Said::default());
    let done = verify(&s, &w, &pending, true);
    assert_eq!(done["done"], true);
    let (_, record) = artifacts(&s);
    assert_eq!(record["audit"]["decisions"]["applied"], 0);
    assert_eq!(record["audit"]["tiers"]["refuted"], 1);
}
