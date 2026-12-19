//! `craft runs retro` reads a record's run directory (`cliRun`) as the system reaches it: an
//! existing one resolved, through its links and with `..` taken from a link's target; a missing
//! one with only its `.` components and trailing slashes folded. So `<dir>`, `<dir>/` and
//! `<dir>/./` are one directory, a run filed through a linked store before the writer resolved it
//! is the one filed resolved after, and `x/lnk/../1-1` is never the `x/1-1` beside it (realm
//! @nick/craft, node #984).
#![expect(
    clippy::unwrap_used,
    reason = "the fixture fails the test loudly, like the tests it serves"
)]

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

use serde_json::{Value, json};

#[cfg(unix)]
#[path = "../../../test-support/linked_run.rs"]
mod linked_run;

/// The lines `craft runs retro --json` prints over the store in `d`.
fn retro(d: &Path) -> Vec<Value> {
    let out = Command::new(env!("CARGO_BIN_EXE_craft"))
        .args(["runs", "retro", "--json", "--store"])
        .arg(d)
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
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

/// A task ledger in `dir`: one process whose host said 100 tokens.
fn ledger(dir: &Path) {
    std::fs::create_dir_all(dir).unwrap();
    let attempt = json!({"type": "attempt", "id": "t", "label": "t", "backend": "opencode",
        "tier": "opus", "got": "answered", "costUsd": 0.5,
        "tokens": {"input": 30, "output": 20, "cacheRead": 40, "cacheWrite": 10, "total": 100}});
    std::fs::write(dir.join("tasks.jsonl"), format!("{attempt}\n")).unwrap();
}

/// A cost-less review the CLI drove in `project` at `ts`, naming `run`.
fn review(project: &str, ts: &str, verdict: &str, run: &str) -> Value {
    json!({"schemaVersion": 1, "kind": "workflow", "name": "review", "driver": "cli",
        "runtime": "opencode", "craftVersion": "1.0.0", "project": project, "branch": "b",
        "ts": ts, "verdict": verdict, "cost": null, "cliRun": run})
}

/// Writes each record under its name into `store` and reads the retro back.
fn filed(store: &Path, records: &[(&str, Value)]) -> Vec<Value> {
    std::fs::create_dir_all(store).unwrap();
    for (name, r) in records {
        std::fs::write(store.join(name), r.to_string()).unwrap();
    }
    retro(store)
}

/// How each record counted is priced, by its file name: `ledger`, `record` or `-`.
fn priced(lines: &[Value]) -> BTreeMap<String, String> {
    lines
        .iter()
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

/// The summary's runs counted and parts folded.
fn counted(lines: &[Value]) -> (Value, Value) {
    let s = lines.iter().find(|l| l["section"] == "summary").unwrap();
    (s["runs"].clone(), s["folded"].clone())
}

#[test]
fn one_directory_spelled_three_ways_is_priced_once_and_its_stopped_part_folds() {
    let d = tempfile::tempdir().unwrap();
    let store = d.path();
    ledger(&store.join("cli").join("1-1"));
    let cli = store.join("cli").display().to_string();
    let triage = json!({"schemaVersion": 1, "kind": "workflow", "name": "triage-findings",
        "runtime": "opencode", "craftVersion": "1.0.0", "project": "/p",
        "ts": "2026-12-09T10-00-00Z", "verdict": "", "cost": null, "cliRun": format!("{cli}/1-1")});
    let lines = filed(
        store,
        &[
            ("a.json", triage),
            (
                "b.json",
                review(
                    "/p",
                    "2026-12-10T10-00-00Z",
                    "INCOMPLETE",
                    &format!("{cli}/1-1/"),
                ),
            ),
            (
                "c.json",
                review(
                    "/p",
                    "2026-12-11T10-00-00Z",
                    "Warning",
                    &format!("{cli}/./1-1"),
                ),
            ),
        ],
    );
    assert_eq!(
        priced(&lines),
        map(&[("a.json", "-"), ("c.json", "ledger")]),
        "{lines:?}"
    );
    assert_eq!(counted(&lines), (json!(2), json!(1)));
}

/// `x/lnk/../1-1`, `lnk` leading to `real/sub`, is `real/1-1`: beside a run in `x/1-1`, two runs
/// each priced from its own ledger, as 0.67.0 priced them.
#[cfg(unix)]
#[test]
fn a_run_reached_through_a_link_and_dot_dot_stays_apart_from_the_directory_a_lexical_fold_names() {
    let d = tempfile::tempdir().unwrap();
    let (via, real, beside, _) = linked_run::lay(&d.path().join("dirs")).unwrap();
    ledger(&real);
    ledger(&beside);
    let lines = filed(
        &d.path().join("store"),
        &[
            (
                "a.json",
                review(
                    "/p",
                    "2026-12-10T10-00-00Z",
                    "Warning",
                    &via.display().to_string(),
                ),
            ),
            (
                "b.json",
                review(
                    "/q",
                    "2026-12-11T10-00-00Z",
                    "Warning",
                    &beside.display().to_string(),
                ),
            ),
        ],
    );
    assert_eq!(
        priced(&lines),
        map(&[("a.json", "ledger"), ("b.json", "ledger")]),
        "{lines:?}"
    );
    assert_eq!(counted(&lines), (json!(2), json!(0)));
}

/// Across the upgrade that made the writer resolve a run directory: a stopped part 0.67.0 filed
/// through a linked store (`alias/1-1`) and the finished record filed resolved (`real/1-1`) are one
/// run, folded together, its ledger priced once by the finished record.
#[cfg(unix)]
#[test]
fn a_stopped_part_filed_through_a_linked_store_folds_into_its_run_filed_resolved() {
    let d = tempfile::tempdir().unwrap();
    let (_, real, _, alias) = linked_run::lay(&d.path().join("dirs")).unwrap();
    ledger(&real);
    let lines = filed(
        &d.path().join("store"),
        &[
            (
                "a.json",
                review(
                    "/p",
                    "2026-12-10T10-00-00Z",
                    "INCOMPLETE",
                    &alias.join("1-1").display().to_string(),
                ),
            ),
            (
                "b.json",
                review(
                    "/p",
                    "2026-12-11T10-00-00Z",
                    "Warning",
                    &real.display().to_string(),
                ),
            ),
        ],
    );
    assert_eq!(priced(&lines), map(&[("b.json", "ledger")]), "{lines:?}");
    assert_eq!(counted(&lines), (json!(1), json!(1)));
}
