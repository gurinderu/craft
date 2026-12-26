use serde_json::json;

use super::said::held_by;
use super::{Unchanged, beside, exit, moved, other_records, unjudged};
use crate::chain::Covered;
use crate::chain::cover::Given;
use crate::git::Diff;
use crate::ledger::LedgerRow;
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

/// What the runs beside the round came to is not known when their directory cannot be listed.
#[test]
fn a_runs_directory_that_cannot_be_listed_ends_the_verdict() {
    let t = tempfile::tempdir().unwrap();
    let find = |run: std::path::PathBuf| {
        let p = PriorRun {
            dir: run.display().to_string(),
            ..prior()
        };
        super::beside::find(&p, |_, _| super::beside::Said::Nothing, |_, _| None)
    };
    assert_eq!(find(t.path().join("r1")), None);
    let why = find(t.path().join("gone/r1")).unwrap();
    assert!(
        why.contains("since round 1 started cannot be listed"),
        "{why}"
    );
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
fn the_records_given_must_be_the_ones_the_rounds_were_given() {
    let of = |ids: &[&str]| -> Given {
        let digest = |id: &&str| (format!("{id} as it stands"), (*id).to_owned());
        ids.iter().map(digest).collect()
    };
    let said = |now: Option<Given>, then: Option<Given>| {
        let chain = Chain {
            given: now,
            ..Chain::default()
        };
        let covered = Covered {
            given: then,
            ..Covered::default()
        };
        other_records(&chain, covered.given.as_ref())
    };
    let (none, one, three) = (of(&[]), of(&["a"]), of(&["a", "b", "c"]));
    assert_eq!(said(Some(three.clone()), Some(three.clone())), None);
    assert_eq!(said(Some(none.clone()), Some(none)), None);
    for (now, then, why) in [
        (
            Some(three),
            Some(one.clone()),
            "did not have as it stands (`b` and 1 more)",
        ),
        (
            Some(one.clone()),
            Some(of(&["a", "b"])),
            "is not given a memory record the branch's rounds were (`b`)",
        ),
        (None, Some(one.clone()), "could not be read"),
        (Some(one), None, "were not given the same memory records"),
        (None, None, "given to this run could not be read"),
    ] {
        let said = said(now, then).unwrap();
        assert!(said.contains(why), "{why}: {said}");
    }
}

#[test]
fn an_inherited_verdict_names_its_report_its_gaps_and_only_findings_it_has() {
    let mut chain = Chain {
        prior: Some(prior()),
        unchanged: Some(Unchanged {
            round: 1,
            head: "h".into(),
            verdict: "Approve".into(),
            of_fixes: false,
            gaps: Vec::new(),
        }),
        ..Chain::default()
    };
    let line = exit(&chain).unwrap().line;
    assert!(line.starts_with("Approve — NOTHING CHANGED since round 1"));
    assert!(line.contains("`/runs/r1/report.md`"), "{line}");
    assert!(line.contains("round 1's verdict was Approve"), "{line}");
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
        downgraded_from: None,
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

/// Only a finding still to be judged asks for its judge again, and only by the marker of its last
/// round: one its author dismissed is no check left to make, and quoted text is no marker.
#[test]
fn a_finding_whose_last_round_left_no_judges_word_ends_the_verdict() {
    let prior = |fate: Fate, why: &str| PriorFinding {
        row: LedgerRow {
            why: why.into(),
            ..LedgerRow::default()
        },
        fate,
        located: false,
        contradicts: None,
        downgraded_from: None,
    };
    let judged = "w — fix incomplete: x";
    for (mark, cause) in [
        (
            " — still-open (adjudicator did not run; kept still-open by default)",
            "its adjudicator gave no valid answer",
        ),
        (
            " — UNVERIFIED (adjudicator could not tell): n",
            "its adjudicator could not tell",
        ),
        (
            " — fix incomplete (severity lowering UNVERIFIED: its red team died): x",
            "no red team verified the lower severity its adjudicator gave",
        ),
    ] {
        let marked = format!("w{mark}");
        assert_eq!(
            unjudged(
                2,
                &[prior(Fate::Pending, judged), prior(Fate::Pending, &marked)]
            ),
            Some(format!(
                "round 2 left an open finding with no judgement that stands: {cause}"
            ))
        );
        assert_eq!(unjudged(2, &[prior(Fate::Carried, &marked)]), None);
        let quoted = format!("w says{mark} — fix incomplete: y");
        assert_eq!(unjudged(2, &[prior(Fate::Pending, &quoted)]), None);
    }
}
