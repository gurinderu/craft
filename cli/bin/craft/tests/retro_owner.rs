//! `craft runs retro` gives each run directory's ledger to the record that owns it over the whole
//! store — the newest record the retro counts naming it, none where one of those is priced by its
//! own cost —, under any filter, and no view prices a directory from its ledger beside a record it
//! prices by its own cost (realm @nick/craft, node #966). Each store here is a case a cold read of
//! an earlier rule found mis-priced.
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the fixture fails the test loudly, like the tests it serves"
)]

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

use serde_json::{Value, json};

/// A store of `records`, each a file name and its record naming a directory of `DIRS` by its
/// index; each directory's ledger one process whose host said 100 tokens.
fn store(records: &[(&str, usize, Value)]) -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    let store = d.path().join("runs");
    for dir in ["1-1", "1-2"] {
        let at = store.join("cli").join(dir);
        std::fs::create_dir_all(&at).unwrap();
        let line = json!({"type": "attempt", "id": "t", "label": "t", "backend": "opencode",
            "tier": "opus", "got": "answered", "costUsd": 0.5,
            "tokens": {"input": 30, "output": 20, "cacheRead": 40, "cacheWrite": 10, "total": 100}});
        std::fs::write(at.join("tasks.jsonl"), format!("{line}\n")).unwrap();
    }
    for (name, dir, record) in records {
        let mut r = record.clone();
        r["cliRun"] = json!(
            store
                .join("cli")
                .join(["1-1", "1-2"][*dir])
                .display()
                .to_string()
        );
        std::fs::write(store.join(name), r.to_string()).unwrap();
    }
    d
}

/// The review the CLI drove at `ts`, `verdict`, with `cost`, in a run of the fold key `head`.
fn review(ts: &str, verdict: &str, cost: bool, head: Option<&str>) -> Value {
    let mut r = json!({"schemaVersion": 1, "kind": "workflow", "name": "review", "driver": "cli",
        "runtime": "opencode", "craftVersion": "1.0.0", "project": "/p", "branch": "b",
        "ts": ts, "verdict": verdict, "cost": cost_of(cost)});
    if let Some(h) = head {
        r["head"] = json!(h);
        r["filesDigest"] = json!("d");
        r["findings"] = json!({"total": 1});
    }
    r
}

/// A native triage at `ts`, `verdict`, with no cost of its own.
fn triage(ts: &str, verdict: &str) -> Value {
    json!({"schemaVersion": 1, "kind": "workflow", "name": "triage-findings",
        "runtime": "opencode", "craftVersion": "1.0.0", "project": "/p", "ts": ts,
        "verdict": verdict, "cost": null})
}

fn cost_of(cost: bool) -> Value {
    if cost {
        json!({"total": 7, "output": 7, "agents": 1, "rule": "per-message"})
    } else {
        Value::Null
    }
}

/// How `craft runs retro --json` with `args` prices each record it counts, by its file name:
/// `ledger`, `record`, or `-` for neither.
fn priced(d: &Path, args: &[&str]) -> BTreeMap<String, String> {
    let out = Command::new(env!("CARGO_BIN_EXE_craft"))
        .args(["runs", "retro", "--json", "--store"])
        .arg(d.join("runs"))
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str::<Value>(l).unwrap())
        .filter(|l| l["section"] == "price")
        .map(|l| {
            let by = l["by"].as_str().unwrap_or("-").to_owned();
            (l["run"].as_str().unwrap().to_owned(), by)
        })
        .collect()
}

fn map(of: &[(&str, &str)]) -> BTreeMap<String, String> {
    of.iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect()
}

/// Case 23: a finished record with a fold key and its own cost, a newer stopped part of its run
/// with the same key and its own cost, and a cost-less third record in that directory. The stopped
/// part folds into the finished record, priced by the two costs summed, which holds the directory:
/// the third record takes no ledger beside the run's own cost.
#[test]
fn a_finished_record_whose_stopped_part_shares_its_fold_key_holds_its_directory() {
    let d = store(&[
        (
            "a.json",
            0,
            review("2026-12-10T10-00-00Z", "Warning", true, Some("h")),
        ),
        (
            "b.json",
            0,
            review("2026-12-11T10-00-00Z", "INCOMPLETE", true, Some("h")),
        ),
        ("c.json", 0, triage("2026-12-12T10-00-00Z", "")),
    ]);
    assert_eq!(
        priced(d.path(), &[]),
        map(&[("a.json", "record"), ("c.json", "-")])
    );
}

/// Case 24: the same, the stopped part in another directory — a run of its own, every part of
/// it stopped, standing by no fold key and priced by its own cost —, and the finished record
/// still holds its own directory.
#[test]
fn a_stopped_part_sharing_a_fold_key_from_another_directory_stands_apart() {
    let d = store(&[
        (
            "a.json",
            0,
            review("2026-12-10T10-00-00Z", "Warning", true, Some("h")),
        ),
        (
            "b.json",
            1,
            review("2026-12-11T10-00-00Z", "INCOMPLETE", true, Some("h")),
        ),
        ("c.json", 0, triage("2026-12-12T10-00-00Z", "")),
    ]);
    assert_eq!(
        priced(d.path(), &[]),
        map(&[("a.json", "record"), ("b.json", "record"), ("c.json", "-")])
    );
}

/// Case 25: one fold key across two directories. The older copy is folded away, so its directory
/// has no owner: a view that drops the newer copy does not price the older one from its ledger.
#[test]
fn a_directory_only_a_folded_copy_names_is_priced_in_no_view() {
    let d = store(&[
        (
            "a.json",
            0,
            review("2026-12-10T10-00-00Z", "Warning", false, Some("h")),
        ),
        (
            "b.json",
            1,
            review("2026-12-11T10-00-00Z", "Warning", false, Some("h")),
        ),
    ]);
    assert_eq!(priced(d.path(), &[]), map(&[("b.json", "ledger")]));
    assert_eq!(
        priced(d.path(), &["--until", "2026-12-11"]),
        map(&[("a.json", "-")])
    );
}

/// Case 26: two records of one directory at the same second, the one read first a run whose
/// every part stopped, which the walk reads back after the other. The owner is the first read, as
/// the fold decides a tie, whatever order a view meets them in.
#[test]
fn a_tie_goes_to_the_record_read_first_whatever_order_the_view_meets_them_in() {
    let d = store(&[
        (
            "a.json",
            0,
            review("2026-12-10T10-00-00Z", "INCOMPLETE", false, None),
        ),
        ("b.json", 0, triage("2026-12-10T10-00-00Z", "")),
    ]);
    assert_eq!(
        priced(d.path(), &[]),
        map(&[("a.json", "ledger"), ("b.json", "-")])
    );
}

/// Low 3: copies A1 (its own cost, Block) and A2 (cost-less, Warning) of one run, beside a
/// cost-less G that is no copy. Read whole, A2 stands for the run and G, the newest, takes the
/// ledger; a view of the blocks counts A1, priced by its own cost, and prices G from no ledger.
#[test]
fn a_view_that_counts_an_own_priced_copy_prices_its_directory_from_no_ledger() {
    let d = store(&[
        (
            "a1.json",
            0,
            review("2026-12-10T10-00-00Z", "Block", true, Some("h")),
        ),
        (
            "a2.json",
            0,
            review("2026-12-11T10-00-00Z", "Warning", false, Some("h")),
        ),
        ("g.json", 0, triage("2026-12-12T10-00-00Z", "Block")),
    ]);
    assert_eq!(
        priced(d.path(), &[]),
        map(&[("a2.json", "-"), ("g.json", "ledger")])
    );
    assert_eq!(
        priced(d.path(), &["--verdict", "block"]),
        map(&[("a1.json", "record"), ("g.json", "-")])
    );
}

/// Low 3 over copies no CLI driver filed, which the retro prices at once rather than defers: A1,
/// priced by its own cost, still holds its directory in a view of the blocks, so G takes no ledger
/// beside it.
#[test]
fn a_view_that_counts_an_own_priced_copy_priced_at_once_prices_its_directory_from_no_ledger() {
    let claude_code = |ts: &str, verdict: &str, cost: bool| {
        let mut r = review(ts, verdict, cost, Some("h"));
        r.as_object_mut().unwrap().remove("driver");
        r["runtime"] = json!("claude-code");
        r
    };
    let d = store(&[
        (
            "a1.json",
            0,
            claude_code("2026-12-10T10-00-00Z", "Block", true),
        ),
        (
            "a2.json",
            0,
            claude_code("2026-12-11T10-00-00Z", "Warning", false),
        ),
        ("g.json", 0, triage("2026-12-12T10-00-00Z", "Block")),
    ]);
    assert_eq!(
        priced(d.path(), &[]),
        map(&[("a2.json", "-"), ("g.json", "ledger")])
    );
    assert_eq!(
        priced(d.path(), &["--verdict", "block"]),
        map(&[("a1.json", "record"), ("g.json", "-")])
    );
}
