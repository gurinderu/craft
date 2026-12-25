use serde_json::{Value, json};

use super::clear_unverified;
use crate::coverage::Exit;
use crate::ledger::LedgerRow;
use crate::profile::Profile;
use crate::read::{Read, ReadEntry, ReadFile};
use crate::rereview::{Fate, PriorFinding, PriorRun, absorb, ledger, unchanged::Unchanged};
use crate::state::{RunState, STATE_VERSION};

const AGENTS: &str = "crates/k8s-contracts/AGENTS.md";

fn run_with(priors: Vec<PriorFinding>) -> RunState {
    let mut s: RunState = serde_json::from_value(json!({
        "version": STATE_VERSION,
        "context": {"repo": "/repo", "base": "origin/main", "spec": "", "craftRoot": null, "craftVersion": null},
        "diff": {"base": "origin/main", "mergeBase": "mb", "head": "h2", "dirty": false, "files": [AGENTS], "stat": "", "log": ""},
        "tracks": [], "light": false, "phase": "done", "tasks": [],
        "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
        "findings": [], "settled": [], "notes": [], "notRun": []
    }))
    .unwrap();
    s.chain.round = 2;
    s.chain.prior = Some(PriorRun {
        dir: "/r1".into(),
        round: 1,
        head: "h1".into(),
        ..PriorRun::default()
    });
    s.chain.priors = priors;
    s
}

fn prior(file: &str, severity: &str, source: &str, fate: Fate) -> PriorFinding {
    PriorFinding {
        row: LedgerRow {
            file: file.into(),
            line: 6,
            severity: severity.into(),
            tier: "unverified".into(),
            disposition: "open".into(),
            source: source.into(),
            rule_id: "INT-001".into(),
            title: "stale doc".into(),
            why: "old".into(),
            ..LedgerRow::default()
        },
        fate,
        located: false,
        contradicts: None,
    }
}

fn entry(profile: &str, lens: &str, files: &[&str], complete: bool) -> ReadEntry {
    ReadEntry {
        profile: profile.into(),
        lens: lens.into(),
        task: format!("lens-{profile}-{lens}-r1"),
        round: 1,
        files: files
            .iter()
            .map(|p| ReadFile {
                path: (*p).into(),
                ..ReadFile::default()
            })
            .collect(),
        complete,
        ..ReadEntry::default()
    }
}

fn read(entries: Vec<ReadEntry>) -> Read {
    Read {
        entries,
        ..Read::default()
    }
}

#[test]
fn clears_stale_unverified_low_when_originating_lens_read_file_cleanly() {
    let profiles = Profile::all().unwrap();
    let mut run = run_with(vec![prior(AGENTS, "Low", "intent", Fate::Unverified)]);
    let r = read(vec![entry("general", "intent", &[AGENTS], true)]);

    clear_unverified(&mut run, &r, &profiles);

    assert_eq!(run.chain.priors[0].fate, Fate::Cleared);
    assert_eq!(run.chain.cleared(), 1);
    assert_eq!(run.chain.tally(), [0, 0, 0, 0, 0, 0]);
    assert!(ledger(&run.chain, &[]).is_empty());
    // An incomplete round conservatively keeps even a Cleared prior open.
    let incomplete = crate::rereview::interrupted::finished_ledger(&run.chain, &[], &[]);
    assert_eq!(incomplete.len(), 1);
    assert_eq!(incomplete[0].disposition, "open");
}

#[test]
fn does_not_clear_when_lens_incomplete_or_mixed_rounds_or_wrong_lens_or_wrong_file() {
    let profiles = Profile::all().unwrap();

    // Incomplete entry alone.
    let mut run = run_with(vec![prior(AGENTS, "Low", "intent", Fate::Unverified)]);
    clear_unverified(
        &mut run,
        &read(vec![entry("general", "intent", &[AGENTS], false)]),
        &profiles,
    );
    assert_eq!(run.chain.priors[0].fate, Fate::Unverified);

    // Round 1 complete, round 2 incomplete -> must NOT clear (tests `all` vs `any`).
    let mut run = run_with(vec![prior(AGENTS, "Low", "intent", Fate::Unverified)]);
    clear_unverified(
        &mut run,
        &read(vec![
            entry("general", "intent", &[AGENTS], true),
            entry("general", "intent", &[AGENTS], false),
        ]),
        &profiles,
    );
    assert_eq!(run.chain.priors[0].fate, Fate::Unverified);

    // Different lens ran cleanly over the same file.
    let mut run = run_with(vec![prior(AGENTS, "Low", "intent", Fate::Unverified)]);
    clear_unverified(
        &mut run,
        &read(vec![entry("general", "security", &[AGENTS], true)]),
        &profiles,
    );
    assert_eq!(run.chain.priors[0].fate, Fate::Unverified);

    // Same lens ran cleanly, but over a different file.
    let mut run = run_with(vec![prior(AGENTS, "Low", "intent", Fate::Unverified)]);
    clear_unverified(
        &mut run,
        &read(vec![entry("general", "intent", &["README.md"], true)]),
        &profiles,
    );
    assert_eq!(run.chain.priors[0].fate, Fate::Unverified);

    // Per-file `general:correctness` does not read prose (`AGENTS.md`), even if listed in files.
    let mut run = run_with(vec![prior(AGENTS, "Low", "correctness", Fate::Unverified)]);
    clear_unverified(
        &mut run,
        &read(vec![entry(
            "general",
            "correctness",
            &[AGENTS, "a.py"],
            true,
        )]),
        &profiles,
    );
    assert_eq!(run.chain.priors[0].fate, Fate::Unverified);
}

#[test]
fn does_not_clear_tracked_set_aside_tool_sourceless_pathless_or_verifiable_priors() {
    let profiles = Profile::all().unwrap();
    let r = read(vec![
        entry("general", "intent", &[AGENTS], true),
        entry("rust", "errors", &["src/lib.rs"], true),
    ]);

    // Tracked by `absorb` (re-reported in this round) -> kept unverified, deduped in `tracked`.
    let mut run = run_with(vec![prior(AGENTS, "Low", "intent", Fate::Unverified)]);
    let mut settled = vec![
        json!({"file": AGENTS, "line": 6, "ruleId": "INT-001", "title": "stale doc", "severity": "Low", "tier": "unverified", "source": "intent"}),
        json!({"file": AGENTS, "line": 7, "ruleId": "INT-001", "title": "stale doc again", "severity": "Low", "tier": "unverified", "source": "intent"}),
    ];
    absorb(&mut run.chain, &mut settled);
    assert_eq!(run.chain.tracked, [0]);
    clear_unverified(&mut run, &r, &profiles);
    assert_eq!(run.chain.priors[0].fate, Fate::Unverified);

    // Author-set-aside unverified prior (`rejected`) -> untouched.
    let mut rejected = prior(AGENTS, "Low", "intent", Fate::Unverified);
    rejected.row.disposition = "rejected".into();
    let mut run = run_with(vec![rejected]);
    clear_unverified(&mut run, &r, &profiles);
    assert_eq!(run.chain.priors[0].fate, Fate::Unverified);

    // Non-Unverified fate (`StillOpen`) -> untouched.
    let mut run = run_with(vec![prior(AGENTS, "Low", "intent", Fate::StillOpen)]);
    clear_unverified(&mut run, &r, &profiles);
    assert_eq!(run.chain.priors[0].fate, Fate::StillOpen);

    // Tool-sourced prior (even if a lens is also in `sources`) -> untouched.
    let mut tool_prior = prior("src/lib.rs", "Low", "errors", Fate::Unverified);
    tool_prior.row.sources = Some(vec![Value::from("clippy"), Value::from("errors")]);
    let mut run = run_with(vec![tool_prior]);
    clear_unverified(&mut run, &r, &profiles);
    assert_eq!(run.chain.priors[0].fate, Fate::Unverified);

    // Verifiable prior (Medium, or failure-path Low with must-fix harm at full depth) -> untouched.
    let mut run = run_with(vec![prior(
        "src/lib.rs",
        "Medium",
        "errors",
        Fate::Unverified,
    )]);
    clear_unverified(&mut run, &r, &profiles);
    assert_eq!(run.chain.priors[0].fate, Fate::Unverified);

    let mut fp_low = prior("src/lib.rs", "Low", "errors", Fate::Unverified);
    fp_low.row.kept.insert("harmLevel".into(), json!("outage"));
    let mut run_full = run_with(vec![fp_low.clone()]);
    clear_unverified(&mut run_full, &r, &profiles);
    assert_eq!(run_full.chain.priors[0].fate, Fate::Unverified);
    // At light depth, a non-promised Low is Route::Skip -> cleared.
    let mut run_light = run_with(vec![fp_low]);
    run_light.light = true;
    clear_unverified(&mut run_light, &r, &profiles);
    assert_eq!(run_light.chain.priors[0].fate, Fate::Cleared);

    // Empty file path or empty source -> untouched.
    let mut run = run_with(vec![
        prior("", "Low", "intent", Fate::Unverified),
        prior(AGENTS, "Low", "", Fate::Unverified),
    ]);
    clear_unverified(&mut run, &r, &profiles);
    assert_eq!(run.chain.priors[0].fate, Fate::Unverified);
    assert_eq!(run.chain.priors[1].fate, Fate::Unverified);

    // Multi-lens unverified Low: only cleared when ALL originating lenses read cleanly.
    let mut multi = prior("src/lib.rs", "Low", "errors", Fate::Unverified);
    multi.row.sources = Some(vec![Value::from("errors"), Value::from("intent")]);
    let mut run = run_with(vec![multi]);
    clear_unverified(&mut run, &r, &profiles);
    assert_eq!(run.chain.priors[0].fate, Fate::Unverified);
    let r_both = read(vec![
        entry("rust", "errors", &["src/lib.rs"], true),
        entry("rust", "intent", &["src/lib.rs"], true),
    ]);
    clear_unverified(&mut run, &r_both, &profiles);
    assert_eq!(run.chain.priors[0].fate, Fate::Cleared);
}

#[test]
fn does_not_clear_on_unchained_unchanged_exited_or_subdirectory_runs() {
    let profiles = Profile::all().unwrap();
    let r = read(vec![entry("general", "intent", &[AGENTS], true)]);

    let mut unchained = run_with(vec![prior(AGENTS, "Low", "intent", Fate::Unverified)]);
    unchained.chain.prior = None;
    clear_unverified(&mut unchained, &r, &profiles);
    assert_eq!(unchained.chain.priors[0].fate, Fate::Unverified);

    let mut unchanged = run_with(vec![prior(AGENTS, "Low", "intent", Fate::Unverified)]);
    unchanged.chain.unchanged = Some(Unchanged::default());
    clear_unverified(&mut unchanged, &r, &profiles);
    assert_eq!(unchanged.chain.priors[0].fate, Fate::Unverified);

    let mut exited = run_with(vec![prior(AGENTS, "Low", "intent", Fate::Unverified)]);
    exited.exit = Some(Exit {
        verdict: "Warning".into(),
        line: "w".into(),
        not_run: None,
        listed: None,
    });
    clear_unverified(&mut exited, &r, &profiles);
    assert_eq!(exited.chain.priors[0].fate, Fate::Unverified);

    let mut subdir = run_with(vec![prior(AGENTS, "Low", "intent", Fate::Unverified)]);
    subdir.context.top = "/repo".into();
    clear_unverified(&mut subdir, &r, &profiles);
    assert_eq!(subdir.chain.priors[0].fate, Fate::Unverified);
}
