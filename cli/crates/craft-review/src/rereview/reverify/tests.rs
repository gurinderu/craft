use serde_json::json;

use super::take;
use crate::ledger::{Deferral, LedgerRow};

const NOTE: &str = "REJECTED BEFORE: 1 is intended · see `f` — rev, 2026-05-01, no link (decision d) · COVERED BY PROJECT RULE: ones are fine (rule r)";
use crate::rereview::{Chain, Fate, PriorFinding, ledger};

fn prior(tier: &str, fate: Fate) -> PriorFinding {
    let f = json!({"file": "src/a.rs", "line": 3, "title": "f returns 1", "severity": "High",
                   "source": "errors", "why": "w"});
    let mut row = LedgerRow::open(&f);
    row.tier = tier.into();
    row.verify_skipped = "set aside before verification by decision d".into();
    row.covered_by = "rule-1".into();
    row.rule_basis = "abc".into();
    row.deferral = Some(Deferral {
        id: "question-1".into(),
        ..Deferral::default()
    });
    row.why = format!(
        "w · {NOTE} (reopened: dismissed as rejected, but the code around it changed — re-verify the justification)"
    );
    if fate == Fate::Carried {
        row.disposition = "rejected".into();
    }
    PriorFinding {
        row,
        fate,
        located: false,
        contradicts: None,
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
    ] {
        assert!(found[0].get(k).is_none(), "{k}: {}", found[0]);
    }
    assert_eq!(
        found[0]["why"],
        json!(
            "w (reopened: dismissed as rejected, but the code around it changed — re-verify the justification)"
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
