//! Whose a run directory's ledger is, checked over random stores through the command's own walk
//! (realm @nick/craft, node #966): stores that mix the review the CLI drove, a Claude Code review,
//! native triage and audit runs, stopped parts that fold into their run or stand for it, re-filed
//! copies sharing a fold key — within a directory and across two, at the same second —, records
//! with their own cost and without, over a few versions, verdicts, names, projects, branches and
//! times. Every store is read whole and under every filter: each `--since` and `--until` at each
//! record's time, each verdict, version, name, project, branch and engine. The invariants:
//!
//! - I1: a view prices each directory from its ledger at most once;
//! - I2: a filtered view's ledger taker is the whole store's, or none;
//! - I3: no view prices a directory from its ledger beside a record it prices by its own cost;
//! - I5: read whole, each directory a counted record names is priced.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::{Value, json};

use crate::runs::FilterArgs;

/// The number of random stores [`every_view_of_a_random_store_prices_each_ledger_once`] reads.
const SEEDS: u64 = 400;

/// A small, seeded generator: the same seed lays the same store.
struct Gen(u64);

impl Gen {
    fn next(&mut self) -> u64 {
        // xorshift64*
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn pick<'a, T>(&mut self, of: &'a [T]) -> &'a T {
        let n = u64::try_from(of.len()).unwrap_or(1);
        &of[usize::try_from(self.next() % n).unwrap_or(0)]
    }

    fn coin(&mut self) -> bool {
        self.next().is_multiple_of(2)
    }
}

/// One record laid: its file name, the directory it names, the record.
struct Laid {
    name: String,
    dir: String,
    record: Value,
}

const TIMES: [&str; 4] = [
    "2026-12-10T10-00-00Z",
    "2026-12-11T10-00-00Z",
    "2026-12-12T10-00-00Z",
    "2026-12-13T10-00-00Z",
];
const VERDICTS: [&str; 5] = [
    "INCOMPLETE",
    "INCOMPLETE",
    "Block (INCOMPLETE)",
    "Warning",
    "Block",
];
const VERSIONS: [&str; 2] = ["1.0.0", "1.1.0"];
const PROJECTS: [&str; 2] = ["/p", "/q"];
const BRANCHES: [&str; 2] = ["b1", "b2"];
const DIRS: [&str; 3] = ["1-1", "1-2", "1-3"];

/// A random store under `store`: every directory's ledger one process whose host said 100
/// tokens and its dollars, and 3 to 9 records naming those directories.
fn lay(store: &Path, seed: u64) -> Vec<Laid> {
    let mut g = Gen(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
    for d in DIRS {
        let dir = store.join("cli").join(d);
        std::fs::create_dir_all(&dir).unwrap();
        let line = json!({"type": "attempt", "id": "t", "label": "t", "backend": "opencode",
            "tier": "opus", "got": "answered", "costUsd": 0.5,
            "tokens": {"input": 30, "output": 20, "cacheRead": 40, "cacheWrite": 10, "total": 100}});
        std::fs::write(dir.join("tasks.jsonl"), format!("{line}\n")).unwrap();
    }
    let n = 3 + g.next() % 7;
    (0..n)
        .map(|i| {
            // The CLI's review (filed in parts), a Claude Code review, native triage and audit.
            let (name, runtime, driver) = *g.pick(&[
                ("review", "opencode", Some("cli")),
                ("review", "opencode", Some("cli")),
                ("review", "claude-code", None),
                ("triage-findings", "opencode", None),
                ("audit", "codex", None),
            ]);
            let dir = store.join("cli").join(g.pick(&DIRS)).display().to_string();
            let mut r = json!({"schemaVersion": 1, "kind": "workflow", "name": name,
            "runtime": runtime, "craftVersion": g.pick(&VERSIONS), "ts": g.pick(&TIMES),
            "verdict": g.pick(&VERDICTS), "project": g.pick(&PROJECTS),
            "branch": g.pick(&BRANCHES), "cliRun": dir,
            "cost": if g.coin() {
                json!({"total": 7, "output": 7, "agents": 1, "rule": "per-message"})
            } else {
                Value::Null
            }});
            if let Some(d) = driver {
                r["driver"] = json!(d);
            }
            // A fold key, from few enough values that copies share one.
            if g.coin() {
                r["head"] = json!(g.pick(&["h1", "h2"]));
                r["filesDigest"] = json!("d");
                r["findings"] = json!({"total": 1});
            }
            Laid {
                // Read in an order of its own, not its time's.
                name: format!("r{:02}-{}.json", g.next() % 100, i),
                dir,
                record: r,
            }
        })
        .collect()
}

/// Each view's ledger takers and own-priced records, by directory, and the directories it prices.
#[derive(Debug, Default, PartialEq)]
struct Priced {
    ledger: BTreeMap<String, Vec<String>>,
    record: BTreeSet<String>,
    priced: BTreeSet<String>,
    counted: BTreeSet<String>,
}

/// `craft runs retro --json` over `store` with `filter` and `engine`, as the command reads it;
/// `None` when the command refuses the view — only an engine no record the filter keeps runs is
/// refused, which the engine views allow.
fn view(
    store: &Path,
    dirs: &BTreeMap<String, String>,
    filter: &FilterArgs,
    engine: Option<&str>,
) -> Option<Priced> {
    let mut out = Vec::new();
    let mut skipped = craft_store::read::Skipped::default();
    super::command(&mut out, store, (&None, filter, engine), true, &mut skipped).ok()?;
    let mut p = Priced::default();
    for line in String::from_utf8(out).unwrap().lines() {
        let l: Value = serde_json::from_str(line).unwrap();
        if l["section"] != "price" {
            continue;
        }
        let Some(run) = l["run"].as_str().map(str::to_owned) else {
            panic!("a price names no run: {l}")
        };
        let dir = dirs[&run].clone();
        p.counted.insert(dir.clone());
        match l["by"].as_str() {
            Some("ledger") => p.ledger.entry(dir.clone()).or_default().push(run),
            Some("record") => {
                p.record.insert(dir.clone());
            }
            _ => continue,
        }
        p.priced.insert(dir);
    }
    Some(p)
}

/// No filter.
fn whole() -> FilterArgs {
    FilterArgs {
        project: None,
        branch: None,
        name: None,
        version: None,
        since: None,
        until: None,
        verdict: None,
    }
}

/// Every filter a store's records give: each time as `--since` and `--until`, each verdict,
/// version, name, project and branch.
fn filters(laid: &[Laid]) -> Vec<FilterArgs> {
    let text = |k: &str| -> BTreeSet<String> {
        laid.iter()
            .filter_map(|l| l.record[k].as_str().map(str::to_owned))
            .collect()
    };
    let mut out = Vec::new();
    for ts in text("ts") {
        out.push(FilterArgs {
            since: Some(ts.clone()),
            ..whole()
        });
        out.push(FilterArgs {
            until: Some(ts),
            ..whole()
        });
    }
    for v in ["incomplete", "block", "warning"] {
        out.push(FilterArgs {
            verdict: Some(v.into()),
            ..whole()
        });
    }
    for v in text("craftVersion") {
        out.push(FilterArgs {
            version: Some(v),
            ..whole()
        });
    }
    for v in text("name") {
        out.push(FilterArgs {
            name: Some(v),
            ..whole()
        });
    }
    for v in text("project") {
        out.push(FilterArgs {
            project: Some(v),
            ..whole()
        });
    }
    for v in text("branch") {
        out.push(FilterArgs {
            branch: Some(v),
            ..whole()
        });
    }
    out
}

/// Each engine a store's records run on, as `--engine` names one.
fn engines(laid: &[Laid]) -> BTreeSet<String> {
    laid.iter()
        .map(|l| {
            let cli = if l.record["driver"] == "cli" {
                "+cli"
            } else {
                ""
            };
            format!(
                "{}{cli} {} r?",
                l.record["runtime"].as_str().unwrap(),
                l.record["craftVersion"].as_str().unwrap()
            )
        })
        .collect()
}

/// The invariants of one view against the whole store's (`whole`), `said` naming it.
fn holds(view: &Priced, whole: &Priced, said: &str) {
    for (dir, takers) in &view.ledger {
        assert_eq!(
            takers.len(),
            1,
            "I1 {said}: {dir} priced from its ledger twice"
        );
        assert_eq!(
            whole.ledger.get(dir),
            Some(takers),
            "I2 {said}: {dir}'s ledger went to another record than the whole store's"
        );
        assert!(
            !view.record.contains(dir),
            "I3 {said}: {dir} priced from its ledger beside a record priced by its own cost"
        );
    }
}

/// Checks every view of the store `seed` lays.
fn check(seed: u64) {
    let tmp = tempfile::tempdir().unwrap();
    let store = tmp.path().join("runs");
    std::fs::create_dir_all(&store).unwrap();
    let laid = lay(&store, seed);
    for l in &laid {
        std::fs::write(store.join(&l.name), l.record.to_string()).unwrap();
    }
    let dirs: BTreeMap<String, String> = laid
        .iter()
        .map(|l| (l.name.clone(), l.dir.clone()))
        .collect();
    let all = view(&store, &dirs, &whole(), None).expect("the whole store reads");
    let said = |what: &str| {
        let records: Vec<String> = laid
            .iter()
            .map(|l| format!("{} {}", l.name, l.record))
            .collect();
        format!("seed {seed}, {what}:\n{}", records.join("\n"))
    };
    holds(&all, &all, &said("whole"));
    for dir in &all.counted {
        assert!(
            all.priced.contains(dir),
            "I5 {}: {dir} is not priced",
            said("whole")
        );
    }
    for f in filters(&laid) {
        let said = said(&format!("{f:?}"));
        // Only an engine no kept record runs is refused; any filter of the store's own reads.
        let v = view(&store, &dirs, &f, None).unwrap_or_else(|| panic!("refused: {said}"));
        holds(&v, &all, &said);
    }
    for e in engines(&laid) {
        if let Some(v) = view(&store, &dirs, &whole(), Some(&e)) {
            holds(&v, &all, &said(&format!("--engine {e}")));
        }
    }
}

#[test]
fn every_view_of_a_random_store_prices_each_ledger_once() {
    for seed in 0..SEEDS {
        check(seed);
    }
}
