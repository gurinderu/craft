//! A review's run keeps a ledger of its tasks (realm @nick/craft, node #892): each task once, as it
//! leaves the pending set — what it was for, how it ended, the changed files and lines a lens was
//! given and the findings it raised —, and once done the tier each finding settled at, by the key
//! its lens raised it under.
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use common::{ids, lens, scout, submit, titled};
use craft_review::step;
use craft_step::ledger::{self, Line, Outcome, Settled, Size};
use serde_json::{Value, json};

/// Drives a run over the fixture to its end: the errors lens raises two findings and is answered
/// off-schema once first; every verifier confirms.
fn driven(out: &std::path::Path) -> std::path::PathBuf {
    let repo = common::fixture(true);
    let run = out.join("run");
    step::start(&common::opts(repo.path(), out)).unwrap();
    let mut s = submit(&run, json!({"scout-rust": scout("small", &["errors"])}));
    let raised = [
        titled("High", 1, "f returns 1"),
        titled("Medium", 1, "f has no doc"),
    ];
    let mut refused_once = false;
    while s["done"] == json!(false) {
        let mut answers = serde_json::Map::new();
        for id in ids(&s) {
            let a = if id == "lens-rust-errors-r1" && !refused_once {
                refused_once = true;
                json!({"not": "a lens answer"})
            } else if let Some(rest) = id.strip_prefix("lens-rust-") {
                let name = rest.split('-').next().unwrap();
                let mine = id == "lens-rust-errors-r1";
                lens(name, if mine { &raised } else { &[] })
            } else if id.starts_with("dedup-") {
                json!({"groups": []})
            } else {
                common::verdict(false)
            };
            answers.insert(id, a);
        }
        s = submit(&run, Value::Object(answers));
    }
    drop(repo);
    run
}

fn settled(lines: &[Line]) -> Vec<&Settled> {
    lines
        .iter()
        .filter_map(|l| {
            if let Line::Settled(s) = l {
                Some(s)
            } else {
                None
            }
        })
        .collect()
}

#[test]
fn every_task_settles_once_with_its_lens_size_and_findings_and_the_tiers_follow() {
    let out = tempfile::tempdir().unwrap();
    let run = driven(out.path());
    let read = ledger::read(&run).unwrap();
    assert_eq!(read.skipped, 0);
    let all = settled(&read.lines);
    let mut seen: Vec<&str> = all.iter().map(|s| s.id.as_str()).collect();
    let n = seen.len();
    seen.sort_unstable();
    seen.dedup();
    assert_eq!(seen.len(), n, "each task settles once: {seen:?}");
    assert!(seen.contains(&"scout-rust"), "{seen:?}");

    let errors = all.iter().find(|s| s.id == "lens-rust-errors-r1").unwrap();
    assert_eq!(
        errors.task,
        json!({"kind": "lens", "profile": "rust", "lens": "errors", "round": 1})
    );
    assert_eq!(errors.outcome, Outcome::Retried);
    assert_eq!(
        errors.size,
        Some(Size {
            files: 1,
            lines: Some(1)
        }),
        "src/lib.rs, one added line"
    );
    let found = errors.findings.as_ref().unwrap();
    assert_eq!(
        found.by_severity,
        [("High".to_owned(), 1), ("Medium".to_owned(), 1)].into()
    );
    assert!(errors.prompt_bytes > 0);
    let scout = all.iter().find(|s| s.id == "scout-rust").unwrap();
    assert_eq!((scout.size, scout.outcome), (None, Outcome::Answered));

    let Some(Line::Verified(v)) = read.lines.last() else {
        panic!("the last line is the run's tiers: {:?}", read.lines.last());
    };
    let confirmed = found
        .keys
        .iter()
        .filter(|k| v.tiers.get(*k).is_some_and(|t| t == "confirmed"))
        .count();
    assert!(confirmed >= 1, "{:?} against {:?}", found.keys, v.tiers);
}

#[test]
fn a_run_dir_with_no_ledger_reads_as_none() {
    let out = tempfile::tempdir().unwrap();
    assert_eq!(ledger::read(out.path()).unwrap(), ledger::Read::default());
}
