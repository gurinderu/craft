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

/// A lens its host abandoned at its deadline settles as abandoned in the submit that heard so, and
/// one whose agent died with no answer as died (realm @nick/craft, node #892).
#[test]
fn an_abandoned_lens_and_one_that_died_settle_as_such() {
    let out = tempfile::tempdir().unwrap();
    let repo = common::fixture(true);
    let (run, s) = common::small_run(repo.path(), out.path());
    common::write_answer(&s, "lens-rust-intent-r1", &lens("intent", &[]).to_string());
    common::write_answer(&s, "lens-rust-tests-r1", &lens("tests", &[]).to_string());
    let abandoned = ["lens-rust-errors-r1".to_owned()];
    let said = step::Said {
        abandoned: &abandoned,
        ..step::Said::default()
    };
    // Correctness wrote nothing: its retries spent, it dies.
    let mut at = step::submit_with(&run, None, &said).unwrap();
    while at["done"] == json!(false) && ids(&at).iter().any(|i| i == "lens-rust-correctness-r1") {
        at = step::submit_with(&run, None, &step::Said::default()).unwrap();
    }
    let read = ledger::read(&run).unwrap();
    let all = settled(&read.lines);
    let outcome = |id: &str| all.iter().find(|s| s.id == id).map(|s| s.outcome);
    assert_eq!(
        outcome("lens-rust-errors-r1"),
        Some(Outcome::Abandoned),
        "{all:?}"
    );
    assert_eq!(
        outcome("lens-rust-correctness-r1"),
        Some(Outcome::Died),
        "{all:?}"
    );
    assert_eq!(outcome("lens-rust-intent-r1"), Some(Outcome::Answered));
    drop(repo);
}

/// Two lenses word one defect at one spot: the dedup folds them into one finding, and each lens's
/// own finding is tiered by the one it settled as (realm @nick/craft, node #892).
#[test]
fn a_finding_folded_into_another_lens_s_is_tiered_by_the_one_it_settled_as() {
    let out = tempfile::tempdir().unwrap();
    let repo = common::fixture(true);
    let run = out.path().join("run");
    step::start(&common::opts(repo.path(), out.path())).unwrap();
    let mut s = submit(&run, json!({"scout-rust": scout("small", &["errors"])}));
    let mine = |id: &str| match id {
        "lens-rust-errors-r1" => vec![titled("High", 1, "f returns the constant one")],
        "lens-rust-correctness-r1" => {
            vec![titled("Medium", 1, "f returns the constant one always")]
        }
        _ => Vec::new(),
    };
    while s["done"] == json!(false) {
        let mut answers = serde_json::Map::new();
        for id in ids(&s) {
            let a = if let Some(rest) = id.strip_prefix("lens-rust-") {
                lens(rest.split('-').next().unwrap(), &mine(&id))
            } else if id.starts_with("dedup-") {
                json!({"groups": []})
            } else {
                common::verdict(false)
            };
            answers.insert(id, a);
        }
        s = submit(&run, Value::Object(answers));
    }
    let read = ledger::read(&run).unwrap();
    let Some(Line::Verified(v)) = read.lines.last() else {
        panic!("the last line is the run's tiers: {:?}", read.lines.last());
    };
    let all = settled(&read.lines);
    for id in ["lens-rust-errors-r1", "lens-rust-correctness-r1"] {
        let keys = &all
            .iter()
            .find(|s| s.id == id)
            .unwrap()
            .findings
            .as_ref()
            .unwrap()
            .keys;
        assert_eq!(keys.len(), 1, "{id}");
        assert_eq!(
            v.tiers.get(&keys[0]).map(String::as_str),
            Some("confirmed"),
            "{id}: {keys:?} against {:?}",
            v.tiers
        );
    }
    drop(repo);
}
