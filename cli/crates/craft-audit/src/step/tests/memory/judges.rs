use super::super::RESUME;
use super::*;

#[test]
fn a_saved_rule_judge_uses_its_pairs_and_a_failed_judge_keeps_the_finding() {
    for failed in [false, true] {
        let (s, commit) = committed(&["tool.py"]);
        let w = Fake::default();
        let mut prior = record("tool.py", "Low", &commit);
        prior["kind"] = json!("rule");
        prior["title"] = json!("this class is accepted");
        let mut a = args(None);
        a.prior_decisions = Some(Ok(json!([prior])));
        let first = open(&s, a, &w);
        lenses(&s, &first, &[finding("Low", "tool.py")]);
        let rule = next(&s.run, &w, &Said::default());
        assert_eq!(rule["phase"], "rule");
        let saved = state::load(&s.run).unwrap().memory;
        let held = next(&s.run, &w, &RESUME);
        assert_eq!(ids(&held), ids(&rule));
        assert_eq!(state::load(&s.run).unwrap().memory, saved);
        if failed {
            next(
                &s.run,
                &w,
                &Said {
                    abandoned: &ids(&held),
                    ..Said::default()
                },
            );
        } else {
            judges(&s, &w, held);
        }
        let (report, record) = artifacts(&s);
        assert_eq!(
            record["audit"]["decisions"]["covered"],
            usize::from(!failed)
        );
        assert_eq!(record["findings"]["total"], usize::from(failed));
        if failed {
            assert!(report.contains("rule judge"), "{report}");
        }
    }
}

#[test]
fn a_match_judges_different_titles_and_failure_keeps_them() {
    for failed in [false, true] {
        let (s, commit) = committed(&["tool.py"]);
        let w = Fake::default();
        let mut prior = record("tool.py", "Low", &commit);
        prior["title"] = json!("the previous wording of this issue");
        let mut a = args(None);
        a.prior_decisions = Some(Ok(json!([prior])));
        let first = open(&s, a, &w);
        lenses(&s, &first, &[finding("Low", "tool.py")]);
        let matched = next(&s.run, &w, &Said::default());
        assert_eq!(matched["phase"], "match");
        let tasks = ids(&matched);
        if failed {
            next(
                &s.run,
                &w,
                &Said {
                    abandoned: &tasks,
                    ..Said::default()
                },
            );
        } else {
            answer(
                &s.run,
                &tasks[0],
                &json!({"verdicts": [{"pair": 0, "same": true, "violates": false, "why": "same cause"}]}),
            );
            next(&s.run, &w, &Said::default());
        }
        let (_, record) = artifacts(&s);
        assert_eq!(
            record["audit"]["decisions"]["applied"],
            usize::from(!failed)
        );
        assert_eq!(record["findings"]["total"], usize::from(failed));
    }
}
