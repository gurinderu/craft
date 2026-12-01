//! A finding's prose that reads like a skill name binds no rubric the installation lacks.

use super::*;

#[test]
fn a_verifier_of_a_finding_naming_the_owning_skill_is_not_incomplete() {
    let s = scratch(&["tool.py"]);
    let w = Fake::default();
    let step = open(&s, args(None), &w);
    let tasks = ids(&step);
    let mut f = finding("High", "tool.py");
    f["why"] = json!("the owning skill decides this, as the rust skill says");
    answer(&s.run, &tasks[0], &found(&[f]));
    for id in &tasks[1..] {
        answer(&s.run, id, &found(&[]));
    }
    let verify = next(&s.run, &w, &Said::default());
    let state = crate::state::load(&s.run).unwrap();
    let task = state
        .tasks
        .iter()
        .find(|t| t.id == ids(&verify)[0])
        .unwrap();
    assert!(task.prompt.contains("the owning skill"), "{}", task.prompt);
    assert!(task.marks.rubric_missing.is_empty(), "{:?}", task.marks);
    answer(
        &s.run,
        &task.id,
        &json!({"verdicts": [{"index": 0, "refuted": false, "citedLineMatches": true,
            "reachable": true, "premiseSupported": true, "behaviourIntended": false,
            "harmSupported": true, "confirmedHarmLevel": "outage", "reason": "observed"}]}),
    );
    let done = next(&s.run, &w, &Said::default());
    assert_eq!(done["verdict"], "Block", "{done}");
}
