use super::super::RESUME;
use super::*;

#[test]
fn a_saved_match_handoff_and_another_pass_use_the_one_recall() {
    let (s, commit) = committed(&["tool.py"]);
    let w = Fake::default();
    let mut a = recalling();
    a.lens_agents = Some(1);
    let start = open(&s, a, &w);
    recall_answer(&s, &start, &recalled(&[record("tool.py", "Low", &commit)]));
    lenses(&s, &start, &[finding("Low", "tool.py")]);
    let matched = next(&s.run, &w, &Said::default());
    assert_eq!(matched["phase"], "match");
    let before = state::load(&s.run).unwrap();
    assert!(
        before
            .memory
            .as_ref()
            .unwrap()
            .inner
            .asked
            .matched
            .is_some()
    );
    let held = next(&s.run, &w, &RESUME);
    assert_eq!(ids(&held), ids(&matched));
    assert_eq!(state::load(&s.run).unwrap().memory, before.memory);
    judges(&s, &w, held);
    let (_, first) = artifacts(&s);
    assert_eq!(first["audit"]["decisions"]["applied"], 1);
    let mut more = next(&s.run, &w, &RESUME);
    assert_eq!(more["pass"], 2);
    clean(&s.run, &more);
    more = next(&s.run, &w, &Said::default());
    judges(&s, &w, more);
    let saved = state::load(&s.run).unwrap();
    assert_eq!(
        saved
            .tasks
            .iter()
            .filter(|t| matches!(t.kind, AuditKind::Recall { .. }))
            .count(),
        1
    );
    let (_, second) = artifacts(&s);
    assert_eq!(
        second["audit"]["decisions"]["applied"], 1,
        "a new pass replaces, not duplicates, the sift"
    );
    assert_eq!(second["memory"], first["memory"]);
}

#[test]
fn degraded_recall_and_a_launcher_degradation_reach_the_step_report_and_record() {
    for (no_recall, failure) in [
        (false, "query"),
        (false, "dead"),
        (false, "pinned"),
        (true, "launcher"),
    ] {
        let (s, _) = committed(&["tool.py"]);
        let w = Fake::default();
        let mut a = recalling();
        a.no_recall = no_recall;
        if no_recall {
            a.recall_degraded = Some("store unavailable".into());
        }
        let start = open(&s, a, &w);
        lenses(&s, &start, &[]);
        let mut abandoned = Vec::new();
        if !no_recall {
            if failure == "dead" {
                abandoned = start["tasks"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|t| t["kind"] == "recall")
                    .map(|t| t["id"].as_str().unwrap().to_owned())
                    .collect();
            } else {
                let mut reply = recalled(&[]);
                if failure == "pinned" {
                    reply["why"] = json!("pinned backend unavailable: store down");
                } else {
                    reply["queryError"] = json!("store unavailable");
                }
                recall_answer(&s, &start, &reply);
            }
        }
        let done = next(
            &s.run,
            &w,
            &Said {
                abandoned: &abandoned,
                ..Said::default()
            },
        );
        assert_eq!(done["done"], true, "{done}");
        assert!(!done["degraded"].as_array().unwrap().is_empty());
        let (report, record) = artifacts(&s);
        assert!(report.contains("DEGRADED"), "{report}");
        assert!(!record["memoryDegraded"].as_array().unwrap().is_empty());
    }
}

#[test]
fn an_old_state_resumes_without_injecting_memory() {
    for version in 1..=3 {
        let (s, _) = committed(&["tool.py"]);
        let w = Fake::default();
        let start = open(&s, args(None), &w);
        let path = state::state_path(&s.run);
        let mut stored: Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        stored["version"] = json!(version);
        stored.as_object_mut().unwrap().remove("memory");
        std::fs::write(&path, stored.to_string()).unwrap();
        clean(&s.run, &start);
        let done = next(&s.run, &w, &Said::default());
        assert_eq!(done["verdict"], "Approve");
        assert!(state::load(&s.run).unwrap().memory.is_none());
        assert!(artifacts(&s).1.get("memory").is_none());
    }
}
