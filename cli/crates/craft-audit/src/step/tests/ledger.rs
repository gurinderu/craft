use craft_step::ledger::{self, Line, Outcome};

use super::{Fake, answer, args, clean, finding, found, ids, next, open, scratch};
use crate::step::Said;

#[test]
fn each_lens_settles_once_in_the_task_ledger_with_the_findings_it_raised() {
    let s = scratch(&["src/a.rs", "src/b.rs"]);
    let w = Fake::default();
    let step = open(&s, args(None), &w);
    let lens = ids(&step);
    answer(&s.run, &lens[0], &found(&[finding("High", "src/a.rs")]));
    let rest = serde_json::json!({"tasks": step["tasks"].as_array().unwrap()[1..].to_vec()});
    clean(&s.run, &rest);
    next(&s.run, &w, &Said::default());
    let read = ledger::read(&s.run).unwrap();
    let settled: Vec<_> = read
        .lines
        .iter()
        .filter_map(|l| {
            if let Line::Settled(s) = l {
                Some(s)
            } else {
                None
            }
        })
        .collect();
    let mut seen: Vec<&str> = settled.iter().map(|s| s.id.as_str()).collect();
    seen.sort_unstable();
    let mut want: Vec<&str> = lens.iter().map(String::as_str).collect();
    want.sort_unstable();
    assert_eq!(seen, want, "every lens once");
    let first = settled.iter().find(|s| s.id == lens[0]).unwrap();
    assert_eq!(first.outcome, Outcome::Answered);
    assert_eq!(first.task["kind"], "lens");
    assert_eq!(
        first.findings.as_ref().unwrap().by_severity,
        [("High".to_owned(), 1)].into()
    );
}
