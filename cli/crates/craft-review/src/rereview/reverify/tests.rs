use serde_json::json;

use super::take;
use crate::agent::Model;
use crate::ledger::{Deferral, LedgerRow};
use crate::state::{Task, TaskKind, TaskState};

const NOTE: &str = "REJECTED BEFORE: 1 is intended · see `f` — rev, 2026-05-01, no link (decision d) · COVERED BY PROJECT RULE: ones are fine (rule r)";
use crate::rereview::{Chain, Fate, PriorFinding, ledger};

fn prior(tier: &str, fate: Fate) -> PriorFinding {
    let f = json!({"file": "src/a.rs", "line": 3, "title": "f returns 1", "severity": "High",
                   "source": "errors", "why": "w"});
    let mut row = LedgerRow::open(&f);
    row.tier = tier.into();
    row.verify_skipped = "set aside before verification by decision d".into();
    row.set_aside_note = format!(" · {NOTE}");
    row.covered_by = "rule-1".into();
    row.rule_basis = "abc".into();
    row.deferral = Some(Deferral {
        id: "question-1".into(),
        ..Deferral::default()
    });
    row.why = format!(
        "w · {NOTE} (reopened: set aside by the project memory before any verifier judged it, but the code around it changed — verify the finding afresh)"
    );
    if fate == Fate::Carried {
        row.disposition = "rejected".into();
    }
    PriorFinding {
        row,
        fate,
        located: false,
        contradicts: None,
        downgraded_from: None,
    }
}

fn chain(priors: Vec<PriorFinding>) -> Chain {
    Chain {
        priors,
        ..Chain::default()
    }
}

#[test]
fn a_reopened_prior_no_verifier_judged_holds_no_verdict() {
    for fate in [Fate::StillOpen, Fate::Regressed] {
        assert!(chain(vec![prior("skipped", fate)]).gating().is_empty());
        assert_eq!(chain(vec![prior("confirmed", fate)]).gating().len(), 1);
    }
}

#[test]
fn it_goes_to_verification_as_a_finding_of_its_own_and_leaves_the_priors_ledger() {
    let mut c = chain(vec![
        prior("skipped", Fate::StillOpen),
        prior("skipped", Fate::Pending),
        prior("skipped", Fate::Regressed),
        prior("skipped", Fate::Carried),
        prior("skipped", Fate::Retired),
        prior("confirmed", Fate::StillOpen),
    ]);
    let (found, note) = take(&mut c);
    assert_eq!(found.len(), 3);
    for k in [
        "tier",
        "verifySkipped",
        "coveredBy",
        "ruleBasis",
        "deferral",
        "setAsideNote",
    ] {
        assert!(found[0].get(k).is_none(), "{k}: {}", found[0]);
    }
    assert_eq!(
        found[0]["why"],
        json!(
            "w (reopened: set aside by the project memory before any verifier judged it, but the code around it changed — verify the finding afresh)"
        ),
        "the memory's notes leave, the round's mark stays"
    );
    assert_eq!(found[0]["title"], json!("f returns 1"));
    assert!(
        note.unwrap()
            .starts_with("3 prior finding(s) the memory set aside")
    );
    let fates: Vec<Fate> = c.priors.iter().map(|p| p.fate).collect();
    assert_eq!(
        fates,
        [
            Fate::Reverify,
            Fate::Reverify,
            Fate::Reverify,
            Fate::Carried,
            Fate::Retired,
            Fate::StillOpen
        ]
    );
    let rows = ledger(&c, &[]);
    assert_eq!(
        rows.len(),
        3,
        "the carried, the retired's tombstone, the confirmed"
    );
    assert!(
        rows.iter()
            .all(|r| r.tier != "skipped" || r.disposition != "open")
    );
    assert_eq!(c.tally()[1], 4, "counted with the still open");
    assert_eq!(take(&mut c), (Vec::new(), None));
}

#[test]
fn a_carry_check_reopening_it_tells_its_verifier_why_without_the_records_text() {
    let mut c = chain(vec![prior("skipped", Fate::Carried)]);
    c.priors[0].row.why = format!("w · {NOTE}");
    let mut t = Task::new(
        "carry-0".into(),
        "carry:src/a.rs:3".into(),
        "p".into(),
        Model::Sonnet,
        json!({}),
        TaskKind::CarryCheck { prior: 0 },
    );
    t.state = TaskState::Answered;
    t.answer = Some(json!({"changed": true, "reason": "r"}));
    super::super::carry_check::judge(&mut c, &[t]);
    let (found, _) = take(&mut c);
    assert_eq!(
        found[0]["why"],
        json!(
            "w (reopened: set aside by the project memory before any verifier judged it, but the code around it changed — verify the finding afresh)"
        )
    );
}

/// A chain of one prior no verifier judged, its row left at `disposition`.
fn unjudged(disposition: &str) -> Chain {
    let f = json!({"severity": "High", "title": "t", "file": "a.rs", "line": 1, "why": "w",
                   "source": "errors", "tier": "unverified"});
    let mut row = LedgerRow::open(&f);
    row.disposition = disposition.into();
    chain(vec![PriorFinding {
        row,
        fate: Fate::Unverified,
        located: false,
        contradicts: None,
        downgraded_from: None,
    }])
}

/// The dispositions a finished round and an incomplete one file `chain`'s priors with.
fn filed(chain: &Chain) -> [String; 2] {
    [
        ledger(chain, &[]),
        crate::rereview::interrupted::finished_ledger(chain, &[], &[]),
    ]
    .map(|rows| rows[0].disposition.clone())
}

/// Its author's word on it stands: it is carried with it, not judged, and so is it a round later.
#[test]
fn an_unjudged_finding_its_author_set_aside_goes_to_no_verifier() {
    for word in ["rejected", "justified", "deferred"] {
        let mut chain = unjudged(word);
        assert_eq!(super::take_unjudged(&mut chain, false), (Vec::new(), None));
        assert_eq!(chain.priors[0].fate, Fate::Unverified, "{word}");
        assert_eq!(filed(&chain), [word, word]);
    }
}

/// A project rule's cover is no word of its author's: the rules are applied to it afresh.
#[test]
fn an_unjudged_finding_a_rule_covered_goes_to_a_verifier_and_is_filed_open() {
    for word in ["covered", "open"] {
        let mut chain = unjudged(word);
        assert_eq!(filed(&chain), ["open", "open"], "{word}");
        let (out, _) = super::take_unjudged(&mut chain, false);
        assert_eq!(out.len(), 1, "{word}");
        assert_eq!(chain.priors[0].fate, Fate::Reverify, "{word}");
    }
}
