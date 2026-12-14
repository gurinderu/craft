//! A run whose record carries no usable cost is priced from its task ledger — the tokens its
//! hosts said they spent — once per run directory, never with an unknown spend read as zero, and
//! dollars only as the host said them (realm @nick/craft, nodes #923, #892).
#![expect(
    clippy::unwrap_used,
    reason = "the fixture fails the test loudly, like the tests it serves"
)]

use craft_store::cost::problem::Problem;
use craft_store::js::{Obj, parse};
use craft_store::retro::ledger::{By, Spent};
use craft_store::retro::{Retro, retro_with};

fn rec(text: &str) -> Obj {
    parse(text).unwrap().as_obj().unwrap().clone()
}

/// A triage record (no CLI driver: not filed in parts) naming `run`, at `ts`, with `cost`.
fn triage(ts: &str, run: &str, cost: &str) -> Obj {
    rec(&format!(
        r#"{{"schemaVersion":1,"ts":"{ts}","kind":"workflow","name":"triage-findings","craftVersion":"1.0.0","project":"/p","cliRun":"{run}","cost":{cost}}}"#
    ))
}

/// A review part the CLI drove, naming `run`, with no cost of its own.
fn part(ts: &str, verdict: &str, run: &str) -> Obj {
    rec(&format!(
        r#"{{"schemaVersion":1,"ts":"{ts}","kind":"workflow","name":"review","driver":"cli","craftVersion":"1.0.0","project":"/p","cliRun":"{run}","verdict":"{verdict}"}}"#
    ))
}

/// 100 tokens in four parts over two attempts, and the dollars the host said.
fn spent(usd: Option<f64>) -> Spent {
    Spent {
        attempts: 2,
        unknown: 0,
        parts: [40.0, 10.0, 30.0, 20.0],
        usd,
    }
}

fn priced(records: Vec<Obj>, at: &str, s: Option<Spent>) -> Retro {
    let mut ledger = |run: &str| (run == at).then_some(s).flatten();
    retro_with("1.0.0", records, &mut ledger).unwrap()
}

#[test]
fn a_run_whose_record_has_no_cost_is_priced_from_its_ledger() {
    let r = priced(
        vec![triage("2026-12-11T10-00-00Z", "/r/1", "null")],
        "/r/1",
        Some(spent(Some(1.5))),
    );
    let k = &r.kinds["triage-findings"];
    assert_eq!((k.priced, k.ledger, k.cost), (1, 1, 100.0), "{k:?}");
    assert_eq!(
        (k.dollars, k.usd, k.usd_per_run()),
        (1, 1.5, Some(1.5)),
        "{k:?}"
    );
    assert!(k.unpriced.is_empty(), "{k:?}");
    assert_eq!(r.prices.len(), 1);
    assert_eq!(r.prices[0].by, Some(By::Ledger));
    assert_eq!(r.prices[0].usd, Some(1.5));
}

#[test]
fn a_usable_record_cost_stands_over_the_ledger() {
    let cost = r#"{"total":7,"output":7,"agents":1,"rule":"per-message"}"#;
    let r = priced(
        vec![triage("2026-12-11T10-00-00Z", "/r/1", cost)],
        "/r/1",
        Some(spent(Some(1.5))),
    );
    let k = &r.kinds["triage-findings"];
    assert_eq!(
        (k.priced, k.ledger, k.cost, k.dollars),
        (1, 0, 7.0, 0),
        "{k:?}"
    );
    assert_eq!(r.prices[0].by, Some(By::Record));
    assert_eq!(r.prices[0].usd, None);
}

#[test]
fn a_ledger_with_an_unknown_spend_leaves_the_run_unpriced_never_priced_as_zero() {
    let mut s = spent(Some(1.5));
    s.unknown = 1;
    let r = priced(
        vec![triage("2026-12-11T10-00-00Z", "/r/1", "null")],
        "/r/1",
        Some(s),
    );
    let k = &r.kinds["triage-findings"];
    assert_eq!(
        (k.priced, k.ledger, k.cost, k.dollars),
        (0, 0, 0.0, 0),
        "{k:?}"
    );
    let why: Vec<&str> = k.unpriced.keys().map(|p| p.as_str()).collect();
    assert_eq!(why, ["partial"]);
    assert_eq!(r.prices[0].by, None);
    assert_eq!(
        r.prices[0].usd, None,
        "an unpriced run carries none of the dollars its ledger said: {:?}",
        r.prices
    );
}

#[test]
fn a_present_but_unusable_record_cost_is_replaced_by_the_ledger() {
    let partial = r#"{"total":7,"output":7,"agents":1,"skipped":1,"rule":"per-message"}"#;
    let overcounted = r#"{"total":7,"output":7,"agents":1}"#;
    for cost in [partial, overcounted] {
        let r = priced(
            vec![triage("2026-12-11T10-00-00Z", "/r/1", cost)],
            "/r/1",
            Some(spent(Some(1.5))),
        );
        let k = &r.kinds["triage-findings"];
        assert_eq!(
            (k.priced, k.ledger, k.cost, k.dollars),
            (1, 1, 100.0, 1),
            "{cost}: {k:?}"
        );
        assert!(k.unpriced.is_empty(), "{cost}: {k:?}");
        assert_eq!(r.prices[0].by, Some(By::Ledger), "{cost}");
    }
}

#[test]
fn a_record_naming_no_run_directory_is_never_sent_to_a_ledger() {
    let rec = rec(
        r#"{"schemaVersion":1,"ts":"2026-12-11T10-00-00Z","kind":"workflow","name":"triage-findings","craftVersion":"1.0.0","project":"/p","cost":null}"#,
    );
    let mut asked = Vec::new();
    let mut ledger = |run: &str| {
        asked.push(run.to_owned());
        Some(spent(Some(1.5)))
    };
    let r = retro_with("1.0.0", vec![rec], &mut ledger).unwrap();
    assert!(asked.is_empty(), "read the ledger of {asked:?}");
    let k = &r.kinds["triage-findings"];
    let why: Vec<&str> = k.unpriced.keys().map(|p| p.as_str()).collect();
    assert_eq!((k.priced, why), (0, vec!["missing"]), "{k:?}");
}

#[test]
fn a_run_with_no_ledger_stays_missing() {
    let r = priced(
        vec![triage("2026-12-11T10-00-00Z", "/r/1", "null")],
        "/r/other",
        Some(spent(None)),
    );
    let k = &r.kinds["triage-findings"];
    assert_eq!((k.priced, k.ledger), (0, 0), "{k:?}");
    let why: Vec<&str> = k.unpriced.keys().map(|p| p.as_str()).collect();
    assert_eq!(why, ["missing"]);
}

#[test]
fn tokens_without_the_hosts_dollars_price_the_run_but_no_dollars() {
    let r = priced(
        vec![triage("2026-12-11T10-00-00Z", "/r/1", "null")],
        "/r/1",
        Some(spent(None)),
    );
    let k = &r.kinds["triage-findings"];
    assert_eq!((k.priced, k.ledger, k.dollars), (1, 1, 0), "{k:?}");
    assert_eq!(k.usd_per_run(), None);
    assert_eq!(r.prices[0].usd, None);
}

#[test]
fn two_records_of_one_run_directory_take_its_ledger_once_by_the_newest() {
    let r = priced(
        vec![
            triage("2026-12-11T11-00-00Z", "/r/1", "null"),
            triage("2026-12-11T10-00-00Z", "/r/1", "null"),
        ],
        "/r/1",
        Some(spent(Some(1.5))),
    );
    let k = &r.kinds["triage-findings"];
    assert_eq!(
        (k.runs, k.priced, k.cost, k.dollars),
        (2, 1, 100.0, 1),
        "{k:?}"
    );
    let newest = r.prices.iter().find(|p| p.by == Some(By::Ledger));
    assert_eq!(newest.map(|p| p.run.as_str()), Some("0"), "{:?}", r.prices);
    let older = r.prices.iter().find(|p| p.run == "1").unwrap();
    assert_eq!(
        (older.by, older.why.map(Problem::as_str)),
        (None, Some("missing")),
        "the older record carries no cost of its own: {:?}",
        r.prices
    );
    let why: Vec<&str> = k.unpriced.keys().map(|p| p.as_str()).collect();
    assert_eq!(why, ["missing"], "{k:?}");
}

#[test]
fn the_newest_record_of_a_run_directory_takes_its_ledger_whatever_order_they_are_read_in() {
    let r = priced(
        vec![
            triage("2026-12-11T10-00-00Z", "/r/1", "null"),
            triage("2026-12-11T11-00-00Z", "/r/1", "null"),
        ],
        "/r/1",
        Some(spent(Some(1.5))),
    );
    let newest = r.prices.iter().find(|p| p.by == Some(By::Ledger));
    assert_eq!(newest.map(|p| p.run.as_str()), Some("1"), "{:?}", r.prices);
}

#[test]
fn a_ledger_that_says_no_process_prices_nothing() {
    let none = Spent {
        attempts: 0,
        unknown: 0,
        parts: [0.0; 4],
        usd: Some(0.0),
    };
    let r = priced(
        vec![triage("2026-12-11T10-00-00Z", "/r/1", "null")],
        "/r/1",
        Some(none),
    );
    let k = &r.kinds["triage-findings"];
    assert_eq!((k.priced, k.ledger), (0, 0), "{k:?}");
    let why: Vec<&str> = k.unpriced.keys().map(|p| p.as_str()).collect();
    assert_eq!(why, ["missing"]);
}

/// A part priced by its own Workflow run's share, `source`.
fn costed(ts: &str, verdict: &str, total: u64, source: &str) -> Obj {
    let mut r = part(ts, verdict, "/r/1");
    let cost = format!(
        r#"{{"total":{total},"output":{total},"agents":1,"rule":"per-message","source":"{source}"}}"#
    );
    r.set("cost", parse(&cost).unwrap());
    r
}

#[test]
fn a_run_filed_in_parts_with_a_usable_cost_keeps_it_over_its_ledger() {
    let r = priced(
        vec![
            costed("2026-12-11T10-00-00Z", "INCOMPLETE", 3, "wf_a"),
            costed("2026-12-11T11-00-00Z", "Warning", 7, "wf_b"),
        ],
        "/r/1",
        Some(spent(Some(2.0))),
    );
    let k = &r.kinds["review (cli)"];
    assert_eq!(
        (k.priced, k.ledger, k.cost, k.dollars),
        (1, 0, 10.0, 0),
        "{k:?}"
    );
}

#[test]
fn a_run_whose_stopped_part_measured_nothing_is_priced_by_its_whole_ledger() {
    let r = priced(
        vec![
            part("2026-12-11T10-00-00Z", "INCOMPLETE", "/r/1"),
            costed("2026-12-11T11-00-00Z", "Warning", 7, "wf_b"),
        ],
        "/r/1",
        Some(spent(Some(2.0))),
    );
    let k = &r.kinds["review (cli)"];
    assert_eq!(
        (k.priced, k.ledger, k.cost, k.usd),
        (1, 1, 100.0, 2.0),
        "{k:?}"
    );
}

#[test]
fn a_price_says_where_it_came_from_in_words() {
    assert_eq!(
        (By::Record.as_str(), By::Ledger.as_str()),
        ("record", "ledger")
    );
}

#[test]
fn a_run_filed_in_parts_takes_its_ledger_once() {
    let r = priced(
        vec![
            part("2026-12-11T10-00-00Z", "INCOMPLETE", "/r/1"),
            part("2026-12-11T11-00-00Z", "Warning", "/r/1"),
        ],
        "/r/1",
        Some(spent(Some(2.0))),
    );
    let k = &r.kinds["review (cli)"];
    assert_eq!(
        (k.runs, k.priced, k.cost, k.usd),
        (1, 1, 100.0, 2.0),
        "{k:?}"
    );
    let plan = &r.flows["review (cli)"].plan;
    assert_eq!(
        (plan.priced, plan.parts, plan.total),
        (1, [40.0, 10.0, 30.0, 20.0], 100.0),
        "a full-plan run's tokens by part come from its ledger too: {plan:?}"
    );
}

#[test]
fn a_ledger_that_measured_nothing_and_said_no_spend_is_partial_never_empty() {
    let none = Spent {
        attempts: 2,
        unknown: 2,
        parts: [0.0; 4],
        usd: None,
    };
    let r = priced(
        vec![part("2026-12-11T10-00-00Z", "Warning", "/r/1")],
        "/r/1",
        Some(none),
    );
    let k = &r.kinds["review (cli)"];
    let why: Vec<&str> = k.unpriced.keys().map(|p| p.as_str()).collect();
    assert_eq!((k.priced, why), (0, vec!["partial"]), "{k:?}");
    assert_eq!(
        r.prices[0]
            .why
            .map(craft_store::cost::problem::Problem::as_str),
        Some("partial")
    );
    let plan = &r.flows["review (cli)"].plan;
    let apart: Vec<&str> = plan.apart.keys().map(|p| p.as_str()).collect();
    assert_eq!(
        apart,
        ["partial"],
        "the full-plan table judges it alike: {plan:?}"
    );
}

/// A run directory one of whose records is priced by its own cost lends its ledger to none: the
/// ledger is the whole directory's spend, which that cost covers in part, so a stopped part's
/// record naming the same directory beside it — older or newer — stays unpriced, never priced again
/// from the whole ledger (realm @nick/craft, node #966).
#[test]
fn a_directory_a_record_prices_by_its_own_cost_lends_its_ledger_to_none() {
    let cost = r#"{"total":7,"output":7,"agents":1,"rule":"per-message"}"#;
    for (stop, finished) in [
        ("2026-12-11T10-00-00Z", "2026-12-11T11-00-00Z"),
        ("2026-12-11T12-00-00Z", "2026-12-11T11-00-00Z"),
    ] {
        let r = priced(
            vec![triage(stop, "/r/1", "null"), triage(finished, "/r/1", cost)],
            "/r/1",
            Some(spent(Some(1.5))),
        );
        let k = &r.kinds["triage-findings"];
        assert_eq!(
            (k.runs, k.priced, k.ledger, k.cost, k.dollars),
            (2, 1, 0, 7.0, 0),
            "{stop}: {k:?}"
        );
        let why: Vec<&str> = k.unpriced.keys().map(|p| p.as_str()).collect();
        assert_eq!(why, ["missing"], "{stop}: {k:?}");
    }
}

/// So too a directory a record the CLI drove names and its own cost prices once every record is
/// read — a record filed in parts, priced at the end (realm @nick/craft, node #966).
#[test]
fn a_directory_a_cli_record_prices_by_its_own_cost_at_the_end_lends_its_ledger_to_none() {
    let cli = |project: &str, cost: &str| {
        rec(&format!(
            r#"{{"schemaVersion":1,"ts":"2026-12-11T10-00-00Z","kind":"workflow","name":"review","driver":"cli","craftVersion":"1.0.0","project":"{project}","cliRun":"/r/1","verdict":"Approve","cost":{cost}}}"#
        ))
    };
    let cost = r#"{"total":7,"output":7,"agents":1,"rule":"per-message"}"#;
    let r = priced(
        vec![cli("/p", cost), cli("/q", "null")],
        "/r/1",
        Some(spent(Some(1.5))),
    );
    let k = &r.kinds["review (cli)"];
    assert_eq!(
        (k.runs, k.priced, k.ledger, k.cost, k.dollars),
        (2, 1, 0, 7.0, 0),
        "{k:?}"
    );
}

/// A stopped part that folds into its run's finished record claims nothing of its own: its cost
/// is summed into the record standing for the run, which alone is judged for the directory's
/// ledger (realm @nick/craft, node #966).
#[test]
fn a_folded_part_s_own_cost_does_not_hold_its_run_s_directory() {
    let cli = |ts: &str, verdict: &str, cost: &str| {
        rec(&format!(
            r#"{{"schemaVersion":1,"ts":"{ts}","kind":"workflow","name":"review","driver":"cli","craftVersion":"1.0.0","project":"/p","cliRun":"/r/1","verdict":"{verdict}","cost":{cost}}}"#
        ))
    };
    let cost = r#"{"total":7,"output":7,"agents":1,"rule":"per-message"}"#;
    let r = priced(
        vec![
            cli("2026-12-11T10-00-00Z", "INCOMPLETE", cost),
            cli("2026-12-11T11-00-00Z", "Approve", "null"),
        ],
        "/r/1",
        Some(spent(Some(1.5))),
    );
    let k = &r.kinds["review (cli)"];
    assert_eq!((k.runs, k.ledger), (1, 1), "{k:?}");
}

/// An older finished record of a run directory — its verdict INCOMPLETE only in brackets, so no
/// stopped part — priced by its own cost holds the directory: the newer cost-less record beside it
/// does not take the whole ledger, the older run's spend counted twice (realm @nick/craft, node
/// #966).
#[test]
fn an_older_finished_record_with_its_own_cost_holds_the_directory() {
    let cli = |ts: &str, verdict: &str, cost: &str| {
        rec(&format!(
            r#"{{"schemaVersion":1,"ts":"{ts}","kind":"workflow","name":"review","driver":"cli","craftVersion":"1.0.0","project":"/p","cliRun":"/r/1","verdict":"{verdict}","cost":{cost}}}"#
        ))
    };
    let cost = r#"{"total":7,"output":7,"agents":1,"rule":"per-message"}"#;
    let r = priced(
        vec![
            cli("2026-12-11T10-00-00Z", "Block (INCOMPLETE)", cost),
            cli("2026-12-11T11-00-00Z", "Warning", "null"),
        ],
        "/r/1",
        Some(spent(Some(1.5))),
    );
    let k = &r.kinds["review (cli)"];
    assert_eq!(
        (k.runs, k.priced, k.ledger, k.cost, k.dollars),
        (2, 1, 0, 7.0, 0),
        "{k:?}"
    );
    let why: Vec<&str> = k.unpriced.keys().map(|p| p.as_str()).collect();
    assert_eq!(why, ["missing"], "{k:?}");
}

/// A run whose every part stopped stands as its newest part, which its parts' summed cost prices:
/// that run holds the directory, so another record naming it does not take its ledger (realm
/// @nick/craft, node #966).
#[test]
fn a_run_whose_every_part_stopped_holds_the_directory_by_its_standing_part() {
    let cli = |ts: &str, project: &str, verdict: &str, cost: &str| {
        rec(&format!(
            r#"{{"schemaVersion":1,"ts":"{ts}","kind":"workflow","name":"review","driver":"cli","craftVersion":"1.0.0","project":"{project}","cliRun":"/r/1","verdict":"{verdict}","cost":{cost}}}"#
        ))
    };
    let cost = r#"{"total":7,"output":7,"agents":1,"rule":"per-message"}"#;
    let r = priced(
        vec![
            cli("2026-12-11T10-00-00Z", "/p", "INCOMPLETE", cost),
            cli("2026-12-11T11-00-00Z", "/p", "INCOMPLETE", cost),
            cli("2026-12-11T12-00-00Z", "/q", "Warning", "null"),
        ],
        "/r/1",
        Some(spent(Some(1.5))),
    );
    let k = &r.kinds["review (cli)"];
    assert_eq!((k.runs, k.ledger, k.dollars), (2, 0, 0), "{k:?}");
}

/// An older copy of a re-filed run is priced by nothing — the retro counts its newest copy — so
/// its own cost holds no directory: the newest copy, cost-less, still takes the ledger once (realm
/// @nick/craft, node #966).
#[test]
fn an_older_copy_of_a_refiled_run_holds_no_directory() {
    let copy = |ts: &str, cost: &str| {
        rec(&format!(
            r#"{{"schemaVersion":1,"ts":"{ts}","kind":"workflow","name":"review","driver":"cli","craftVersion":"1.0.0","project":"/p","branch":"b","head":"abc","filesDigest":"d","findings":{{"total":1}},"cliRun":"/r/1","verdict":"Warning","cost":{cost}}}"#
        ))
    };
    let cost = r#"{"total":7,"output":7,"agents":1,"rule":"per-message"}"#;
    let r = priced(
        vec![
            copy("2026-12-11T10-00-00Z", cost),
            copy("2026-12-11T11-00-00Z", "null"),
        ],
        "/r/1",
        Some(spent(Some(1.5))),
    );
    assert_eq!(r.folded, 1, "the older copy folds into the newest");
    let k = &r.kinds["review (cli)"];
    assert_eq!(
        (k.runs, k.priced, k.ledger, k.cost),
        (1, 1, 1, 100.0),
        "{k:?}"
    );
}

/// The library counts a run whose every part stopped as the store's walk does: standing as its
/// newest part, folded by no fold key — beside a finished run of the same key in another directory
/// that it does not fold into (realm @nick/craft, node #966).
#[test]
fn a_run_whose_every_part_stopped_is_folded_by_no_fold_key() {
    let cli = |ts: &str, run: &str, verdict: &str| {
        rec(&format!(
            r#"{{"schemaVersion":1,"ts":"{ts}","kind":"workflow","name":"review","driver":"cli","craftVersion":"1.0.0","project":"/p","branch":"b","head":"h","filesDigest":"d","findings":{{"total":1}},"cliRun":"{run}","verdict":"{verdict}","cost":null}}"#
        ))
    };
    let r = priced(
        vec![
            cli("2026-12-11T10-00-00Z", "/r/1", "Warning"),
            cli("2026-12-11T11-00-00Z", "/r/2", "INCOMPLETE"),
        ],
        "/r/1",
        Some(spent(None)),
    );
    assert_eq!((r.runs, r.folded), (2, 0));
}
