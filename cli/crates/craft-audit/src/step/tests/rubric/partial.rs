//! A partial dimension contributes candidates, never an unverified Block or clean coverage.

use super::*;

#[test]
fn partial_candidates_still_need_valid_findings_and_evidence() {
    for malformed in [true, false] {
        let s = scratch(&["tool.py"]);
        let w = Fake::default();
        let step = crate::step::start(
            &crate::step::StartOptions {
                cwd: s.repo.clone(),
                run_dir: s.run.clone(),
                args: args(None),
                gate: None,
                dimensions: Some(crate::dimensions::DimensionSetup::default()),
            },
            &w,
        )
        .unwrap();
        for id in ids(&step) {
            let mut a = found(&[]);
            if id.starts_with("dimension-") {
                a["evidence"] = json!("Evidence: read files");
            }
            if id == "dimension-1-architecture" {
                a["rubricRead"] = json!([]);
                a["findings"] = json!([finding("High", "tool.py")]);
                if malformed {
                    a["findings"][0]["severity"] = json!("invented");
                } else {
                    a["evidence"] = json!("Evidence: ");
                }
            }
            answer(&s.run, &id, &a);
        }
        let retry = next(&s.run, &w, &Said::default());
        assert_eq!(ids(&retry), ["dimension-1-architecture"]);
        let state = crate::state::load(&s.run).unwrap();
        let task = state
            .tasks
            .iter()
            .find(|t| t.id == "dimension-1-architecture")
            .unwrap();
        assert!(task.answer.is_none());
        assert_eq!(task.state, craft_step::TaskState::Pending);
    }
}

#[test]
fn one_incomplete_dimension_keeps_only_its_independently_verified_block() {
    for (missing, vote_kind, expected, confirmed) in [
        (false, "confirm", "Block (INCOMPLETE)", 1),
        (true, "confirm", "Block (INCOMPLETE)", 1),
        (false, "refute", "Warning (INCOMPLETE)", 0),
        (false, "unread", "Warning (INCOMPLETE)", 0),
    ] {
        let s = scratch(&["tool.py"]);
        let w = Fake::default();
        let step = crate::step::start(
            &crate::step::StartOptions {
                cwd: s.repo.clone(),
                run_dir: s.run.clone(),
                args: args(None),
                gate: None,
                dimensions: Some(crate::dimensions::DimensionSetup::default()),
            },
            &w,
        )
        .unwrap();
        let target = "dimension-1-architecture";
        if missing {
            let mut state = crate::state::load(&s.run).unwrap();
            state
                .tasks
                .iter_mut()
                .find(|t| t.id == target)
                .unwrap()
                .marks
                .rubric_missing
                .push("unavailable installed rule".into());
            crate::state::save(&s.run, &state).unwrap();
        }
        for id in ids(&step) {
            let mut a = found(&[]);
            if id.starts_with("dimension-") {
                a["evidence"] = json!("Evidence: inspected the project");
            }
            if id == target {
                a["findings"] = json!([finding("High", "tool.py")]);
                a["rubricRead"] = json!([]);
                a["blocked"] = json!({"couldNotLook": true, "what": "installed rubric unread"});
            }
            answer(&s.run, &id, &a);
        }
        let verify = next(&s.run, &w, &Said::default());
        assert_eq!(verify["phase"], "verify", "{verify}");
        let mut vote = json!({"verdicts": [{"index": 0, "refuted": vote_kind == "refute",
            "citedLineMatches": true, "reachable": true, "premiseSupported": true,
            "behaviourIntended": false, "narrowEdgeCase": false, "testStrengthOnly": false, "harmSupported": true,
            "confirmedHarmLevel": "outage", "reason": "independently reproduced"}]});
        if vote_kind == "unread" {
            vote["rubricRead"] = json!([]);
        }
        answer(&s.run, &ids(&verify)[0], &vote);
        let done = next(&s.run, &w, &Said::default());
        assert_eq!(done["verdict"], expected, "{done}");
        let report = std::fs::read_to_string(report_path(&s.run)).unwrap();
        assert!(
            report.contains("architecture: NOT RUN (INCOMPLETE: installed rubric"),
            "{report}"
        );
        assert!(report.contains(&format!("**{expected}**")), "{report}");
        let calls = w.calls.borrow();
        let record = &calls[0]["record"];
        assert_eq!(record["verdict"], done["verdict"]);
        assert_eq!(record["audit"]["tiers"]["confirmed"], confirmed);
        assert_dimension_coverage(record);
    }
}

fn assert_dimension_coverage(record: &serde_json::Value) {
    for dim in record["audit"]["dimensions"].as_array().unwrap() {
        if dim["name"] == "architecture" {
            assert_eq!(dim["status"], "not-run", "{dim}");
            assert!(
                dim["why"]
                    .as_str()
                    .unwrap()
                    .contains("INCOMPLETE: installed rubric")
            );
        } else {
            assert_eq!(dim["status"], "ran", "{dim}");
        }
    }
}
