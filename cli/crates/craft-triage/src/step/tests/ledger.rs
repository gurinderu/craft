use craft_step::ledger::{self, Line};

use super::run_case;
use crate::field::At;
use crate::parity::cases;

#[test]
fn every_task_a_triage_settled_is_in_its_ledger_once() {
    let name = cases()[0].at("name").as_str().unwrap().to_owned();
    let (_, dir, _) = run_case(&name, &[]);
    let read = ledger::read(dir.path()).unwrap();
    assert_eq!(read.skipped, 0);
    let mut ids: Vec<&str> = read
        .lines
        .iter()
        .filter_map(|l| {
            if let Line::Settled(s) = l {
                Some(s.id.as_str())
            } else {
                None
            }
        })
        .collect();
    assert!(!ids.is_empty(), "a triage that ran agents settles them");
    let n = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), n, "each once: {ids:?}");
}
