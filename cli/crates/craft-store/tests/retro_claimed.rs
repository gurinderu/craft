//! A view that counts a record priced at once by its own cost holds the run directory it names, so
//! no record of the view takes that directory's ledger beside it — whoever owns the ledger over the
//! whole store, and however the two records spell the directory.
#![expect(
    clippy::unwrap_used,
    reason = "the fixture fails the test loudly, like the tests it serves"
)]

use craft_store::js::{Obj, parse};
use craft_store::parts::Parts;
use craft_store::retro::ledger::Spent;
use craft_store::retro::{Retro, add_record, settle};

fn rec(text: &str) -> Obj {
    parse(text).unwrap().as_obj().unwrap().clone()
}

/// A review no CLI driver filed — not in parts, so priced at once by a usable cost — at `ts`,
/// naming `run`, one copy of the run its fold key names.
fn review(ts: &str, verdict: &str, run: &str, cost: &str) -> Obj {
    rec(&format!(
        r#"{{"schemaVersion":1,"ts":"{ts}","kind":"workflow","name":"review","runtime":"claude-code","craftVersion":"1.0.0","project":"/p","branch":"b","head":"h","filesDigest":"d","findings":{{"total":1}},"cliRun":"{run}","verdict":"{verdict}","cost":{cost}}}"#
    ))
}

/// A triage naming `run` at `ts`, with no cost of its own.
fn triage(ts: &str, run: &str) -> Obj {
    rec(&format!(
        r#"{{"schemaVersion":1,"ts":"{ts}","kind":"workflow","name":"triage-findings","craftVersion":"1.0.0","project":"/p","cliRun":"{run}","verdict":"Block","cost":null}}"#
    ))
}

/// Every record noted over the whole store, as the walk notes them, and only those `view` keeps
/// counted; the ledger of `/r/1` one process of 100 tokens.
fn view(all: &[(&str, Obj)], view: &[&str]) -> Retro {
    let mut parts = Parts::default();
    for (id, r) in all {
        parts.note(id, r);
    }
    let mut out = Retro::default();
    for (id, r) in all.iter().filter(|(id, _)| view.contains(id)) {
        add_record(&mut out, id, r).unwrap();
    }
    let mut ledger = |run: &str| {
        (run == "/r/1").then_some(Spent {
            attempts: 1,
            unknown: 0,
            parts: [30.0, 20.0, 40.0, 10.0],
            usd: Some(0.5),
        })
    };
    settle(&mut out, &parts, &mut ledger);
    out
}

/// Over the whole store the newest copy `a2`, cost-less, stands for the review's run, so no record
/// priced by its own cost names `/r/1` and the triage `g`, the newest, owns its ledger. A view of
/// Block verdicts counts the older copy `a1` instead, priced by its own cost: `g` takes no ledger
/// beside it, whether `a1` names the directory as `g` does or with a trailing slash.
#[test]
fn an_own_priced_record_a_view_counts_holds_its_directory_against_the_store_s_owner() {
    let cost = r#"{"total":7,"output":7,"agents":1,"rule":"per-message"}"#;
    for spelled in ["/r/1", "/r/1/", "/r/./1"] {
        let all = [
            ("a1", review("2026-12-10T10-00-00Z", "Block", spelled, cost)),
            (
                "a2",
                review("2026-12-11T10-00-00Z", "Warning", spelled, "null"),
            ),
            ("g", triage("2026-12-12T10-00-00Z", "/r/1")),
        ];
        let whole = view(&all, &["a2", "g"]);
        assert_eq!(whole.kinds["triage-findings"].ledger, 1, "{spelled}");
        let blocks = view(&all, &["a1", "g"]);
        assert!(blocks.claimed.contains("/r/1"), "{spelled}: {blocks:?}");
        let g = &blocks.kinds["triage-findings"];
        assert_eq!(
            (g.priced, g.ledger, g.dollars),
            (0, 0, 0),
            "{spelled}: {g:?}"
        );
        assert_eq!(blocks.kinds["review"].priced, 1, "{spelled}");
    }
}

/// A record deferred for its ledger claims nothing: the cost-less triage counted alone takes its
/// directory's ledger.
#[test]
fn a_record_deferred_for_its_ledger_claims_no_directory() {
    let all = [("g", triage("2026-12-12T10-00-00Z", "/r/1"))];
    let r = view(&all, &["g"]);
    assert!(r.claimed.is_empty(), "{r:?}");
    assert_eq!(r.kinds["triage-findings"].ledger, 1);
}
