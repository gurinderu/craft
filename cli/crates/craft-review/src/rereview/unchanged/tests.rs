use serde_json::json;

use super::said::held_by;
use super::{Unchanged, beside, exit, moved, new_records};
use crate::chain::Covered;
use crate::git::Diff;
use crate::ledger::LedgerRow;
use crate::read::Held;
use crate::rereview::{Chain, Fate, PriorFinding, PriorRun};

fn branch(head: &str, dirty: bool) -> Diff {
    serde_json::from_value(json!({
        "base": "origin/main", "mergeBase": "m", "head": head, "dirty": dirty,
        "files": ["a.rs"], "stat": "", "log": ""
    }))
    .unwrap()
}

fn prior() -> PriorRun {
    PriorRun {
        dir: "/runs/r1".into(),
        round: 1,
        head: "h".into(),
        ..PriorRun::default()
    }
}

#[test]
fn only_the_commit_a_finished_round_read_to_its_head_is_the_same_one() {
    assert_eq!(moved(&prior(), &branch("h", false)), None);
    let unfinished = PriorRun {
        incomplete: true,
        ..prior()
    };
    let earlier = PriorRun {
        since: "g".into(),
        ..prior()
    };
    for (p, b, why) in [
        (unfinished, branch("h", false), "round 1 ended INCOMPLETE"),
        (earlier, branch("h", false), "from an earlier round's head"),
        (prior(), branch("i", false), "HEAD is another commit"),
        (prior(), branch("h", true), "uncommitted changes"),
    ] {
        let said = moved(&p, &b).unwrap();
        assert!(said.contains(why), "{why}: {said}");
    }
}

fn held(id: &str, text: &str) -> Held {
    Held {
        id: id.into(),
        text: text.into(),
        ..Held::default()
    }
}

#[test]
fn a_list_of_untracked_files_git_could_not_give_matches_none() {
    let of = |now: &str, then: &str| {
        let chain = Chain {
            untracked: now.into(),
            ..Chain::default()
        };
        let covered = Covered {
            untracked: then.into(),
            ..Covered::default()
        };
        beside(&chain, &covered)
    };
    assert!(of("a", "a"));
    assert!(!of("a", "b") && !of("a", "") && !of("", ""));
}

#[test]
fn a_record_the_rounds_had_as_it_stands_is_no_new_one() {
    let mut chain = Chain {
        given: Some(vec![held("a", "1"), held("b", "2"), held("c", "3")]),
        ..Chain::default()
    };
    let had = |records: &[Held]| Covered {
        records: records.iter().map(Held::digest).collect(),
        ..Covered::default()
    };
    // What it says counts, not the id it came by.
    let all = had(&[held("c", "3"), held("x", "1"), held("b", "2")]);
    assert_eq!(new_records(&chain, &all), None);
    let said = new_records(&chain, &had(&[held("a", "1"), held("b", "1")])).unwrap();
    assert!(said.contains("(`b` and 1 more)"), "{said}");
    let wider = Held {
        scope: "src".into(),
        ..held("a", "1")
    };
    let kind = Held {
        kind: "rule".into(),
        ..held("a", "1")
    };
    let lens = Held {
        lens: "errors".into(),
        ..held("a", "1")
    };
    let deferred = Held {
        deferred: true,
        ..held("a", "1")
    };
    for other in [wider, kind, lens, deferred] {
        chain.given = Some(vec![other]);
        let said = new_records(&chain, &all).unwrap();
        assert!(said.contains("(`a`)"), "{said}");
    }
    chain.given = None;
    let said = new_records(&chain, &all).unwrap();
    assert!(said.contains("could not be read"));
}

#[test]
fn an_inherited_verdict_names_its_report_its_gaps_and_only_findings_it_has() {
    let mut chain = Chain {
        prior: Some(prior()),
        unchanged: Some(Unchanged {
            round: 1,
            head: "h".into(),
            verdict: "Approve".into(),
            gaps: Vec::new(),
        }),
        ..Chain::default()
    };
    let line = exit(&chain).unwrap().line;
    assert!(line.starts_with("Approve — NOTHING CHANGED since round 1"));
    assert!(line.contains("`/runs/r1/report.md`"), "{line}");
    assert!(
        !line.contains("open findings") && !line.contains("it named"),
        "{line}"
    );
    chain.priors.push(PriorFinding {
        row: LedgerRow {
            disposition: "open".into(),
            ..LedgerRow::default()
        },
        fate: Fate::Pending,
        located: false,
        contradicts: None,
    });
    assert!(
        exit(&chain)
            .unwrap()
            .line
            .contains("its open findings stay open")
    );
    let u = Unchanged {
        gaps: vec!["a.zig unread".into(), "b".into()],
        ..Unchanged::default()
    };
    assert!(held_by(&chain, &u).contains("it named: a.zig unread; b"));
}
