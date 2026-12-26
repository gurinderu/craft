//! A clippy run may report on another package's file, so one that did not finish clean leaves its
//! tool's name on the track (`Track::unfinished`), and no prior of that tool is retired by the
//! clean scans of the others.

use std::time::Duration;

use super::alone::Kept;
use super::devshell_tests::{HAS_SHELL, World, gate_of, world};
use super::tests::{HANGS, git, setup, tool};
use super::{Gate, Status, run};
use crate::rereview::{Fate, PriorFinding, PriorRun, Tracked, clear_unverified};
use crate::state::{RunState, Track};

/// The file the prior is on, of the first package; the last package is the one whose run may
/// report on it too.
const FILE: &str = "p0/src/lib.rs";

const BOTH: [&str; 2] = ["clippy", "clippy-pedantic"];

/// The gate over `packages` standalone packages, each with a changed file, `cargo` running `plain`
/// for the gate's clippy run on the last one and `pedantic` for the pedantic pass on it, every
/// other run clean.
fn gated(packages: usize, plain: &str, pedantic: &str, budget: Duration) -> Gate {
    let (dir, tools, run_dir) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let d = dir.path();
    git(d, &["init", "-q", "-b", "main"]);
    for i in 0..packages {
        std::fs::create_dir_all(d.join(format!("p{i}/src"))).unwrap();
        let manifest = format!("[package]\nname = \"p{i}\"\n");
        std::fs::write(d.join(format!("p{i}/Cargo.toml")), manifest).unwrap();
    }
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "init"]);
    let files: Vec<String> = (0..packages).map(|i| format!("p{i}/src/lib.rs")).collect();
    for f in &files {
        std::fs::write(d.join(f), "pub fn f() {}\n").unwrap();
    }
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "feat: files"]);
    let last = format!("p{}/Cargo.toml", packages - 1);
    let cargo = format!(
        "case \"$*\" in\n*{last}*clippy::pedantic*) {pedantic} ;;\n*{last}*) {plain} ;;\nesac"
    );
    tool(tools.path(), "cargo", &cargo);
    run(
        d,
        crate::git::Since::MergeBase("HEAD~1"),
        &[Track::new("rust", files)],
        &setup(tools.path(), budget),
        run_dir.path(),
    )
    .0
}

/// What the next round makes of an unverified prior of `tool` on [`FILE`] after `gate`.
fn fate(gate: &Gate, tool: &str) -> Fate {
    let mut state: RunState = serde_json::from_value(serde_json::json!({
        "version": crate::state::STATE_VERSION,
        "context": {
            "repo": "/repo", "base": "origin/main", "spec": "",
            "craftRoot": null, "craftVersion": null, "reReview": "fixes"
        },
        "diff": {"base": "origin/main", "mergeBase": "mb", "head": "h2", "dirty": false, "files": [FILE], "stat": "", "log": ""},
        "tracks": [], "light": false, "phase": "done", "tasks": [],
        "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
        "findings": [], "settled": [], "notes": [], "notRun": []
    }))
    .unwrap();
    state.chain.prior = Some(PriorRun::default());
    state.chain.priors = vec![PriorFinding {
        row: crate::ledger::LedgerRow {
            file: FILE.into(),
            line: 1,
            severity: "Low".into(),
            tier: "unverified".into(),
            disposition: "open".into(),
            source: tool.into(),
            tool_rule: "clippy::x".into(),
            title: "m".into(),
            ..crate::ledger::LedgerRow::default()
        },
        fate: Fate::Unverified,
        located: false,
        contradicts: None,
    }];
    state.gate = gate.clone();
    clear_unverified(
        &mut state,
        &crate::profile::Profile::all().unwrap(),
        &Tracked::default(),
    );
    state.chain.priors[0].fate
}

/// Whether some run of `tool` vouched for [`FILE`].
fn vouched(gate: &Gate, tool: &str) -> bool {
    let mut scans = gate.tracks.iter().flat_map(|t| &t.tool_scans);
    scans.any(|s| s.tool == tool && s.files.iter().any(|f| f == FILE))
}

/// An error clippy prints, under `code`, before it fails.
fn error(code: &str) -> String {
    let line = serde_json::json!({"reason": "compiler-message", "manifest_path": "p1/Cargo.toml",
        "message": {"level": "error", "code": {"code": code}, "message": "e",
        "spans": [{"file_name": "p1/src/lib.rs", "line_start": 1, "is_primary": true}]}});
    format!("printf '%s\\n' '{line}'; exit 101")
}

const ENOUGH: Duration = Duration::from_secs(30);
const SHORT: Duration = Duration::from_secs(3);

/// Every run clean: nothing is left unfinished and each row retires, over as many packages as the
/// gate lints.
#[test]
fn a_prior_retires_when_every_clippy_run_finished_clean() {
    for packages in [2, 6] {
        let gate = gated(packages, "exit 0", "exit 0", ENOUGH);
        assert_eq!(gate.tracks[0].unfinished, Vec::<String>::new());
        for t in BOTH {
            assert_eq!(fate(&gate, t), Fate::Cleared, "{t} of {packages}");
        }
    }
}

/// The last package's own run did not finish clean, whatever stopped it; the pedantic pass is then
/// due and never run.
#[test]
fn a_clippy_run_that_did_not_finish_clean_keeps_every_clippy_prior() {
    for (plain, budget, status) in [
        (HANGS, SHORT, Status::Unknown),
        (&error("E0308"), ENOUGH, Status::Fail),
        (&error("E0514"), ENOUGH, Status::Unknown),
        ("exit 101", ENOUGH, Status::Unknown),
        (
            "echo 'error: no such command: `clippy`' >&2; exit 101",
            ENOUGH,
            Status::Unknown,
        ),
    ] {
        let gate = gated(2, plain, "exit 0", budget);
        assert_eq!(gate.tracks[0].status, status, "{plain}");
        assert!(vouched(&gate, "clippy"), "{plain}: {gate:?}");
        assert_eq!(gate.tracks[0].unfinished, BOTH, "{plain}");
        for t in BOTH {
            assert_eq!(fate(&gate, t), Fate::Unverified, "{t}: {plain}");
        }
    }
}

/// The same of the pedantic pass: the track passes, and the first package's pass is clean.
#[test]
fn a_pedantic_pass_that_did_not_finish_clean_keeps_every_clippy_prior() {
    for (pedantic, budget) in [
        (HANGS, SHORT),
        (&error("E0308"), ENOUGH),
        ("exit 101", ENOUGH),
    ] {
        let gate = gated(2, "exit 0", pedantic, budget);
        assert_eq!(gate.tracks[0].status, Status::Pass, "{pedantic}");
        for t in BOTH {
            assert!(vouched(&gate, t), "{t}: {pedantic}: {gate:?}");
        }
        assert_eq!(gate.tracks[0].unfinished, ["clippy-pedantic"], "{pedantic}");
        for t in BOTH {
            assert_eq!(fate(&gate, t), Fate::Unverified, "{t}: {pedantic}");
        }
    }
}

/// A package past the cap is due both runs and given neither.
#[test]
fn a_package_past_the_cap_keeps_every_clippy_prior() {
    let gate = gated(7, "exit 0", "exit 0", ENOUGH);
    for t in BOTH {
        assert!(vouched(&gate, t), "{t}: {gate:?}");
    }
    assert_eq!(gate.tracks[0].unfinished, BOTH);
    for t in BOTH {
        assert_eq!(fate(&gate, t), Fate::Unverified, "{t}");
    }
}

/// No run started at all: the budget is spent, or the dev shell does not enter.
#[test]
fn runs_that_never_started_are_left_unfinished() {
    let spent = gated(2, "exit 0", "exit 0", Duration::ZERO);
    let broken = gate_of(&World {
        nix: Some((HAS_SHELL, "exit 1")),
        ..world()
    });
    for gate in [&spent, &broken.gate] {
        assert_eq!(gate.tracks[0].status, Status::Unknown, "{gate:?}");
        assert_eq!(gate.tracks[0].unfinished, BOTH, "{gate:?}");
    }
}

/// With no package to lint no run is due.
#[test]
fn a_change_no_package_holds_leaves_no_run_unfinished() {
    let repo = super::tests::repo();
    let (tools, run_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (gate, _) = run(
        repo.path(),
        crate::git::Since::MergeBase("HEAD~1"),
        &[Track::new("rust", vec!["a.rs".into()])],
        &setup(tools.path(), ENOUGH),
        run_dir.path(),
    );
    assert_eq!(gate.tracks[0].status, Status::Nothing);
    assert_eq!(gate.tracks[0].unfinished, Vec::<String>::new());
}

#[test]
fn the_unfinished_tools_are_kept_and_a_gate_written_before_them_still_loads() {
    let kept = |track: &str| -> Kept {
        serde_json::from_str(&format!(
            r#"{{"head":"h","mergeBase":"mb","gate":{{"tracks":[{track}]}},"seeds":[]}}"#
        ))
        .unwrap()
    };
    let old = kept(r#"{"profile":"rust","status":"pass"}"#);
    assert_eq!(old.gate.tracks[0].unfinished, Vec::<String>::new());
    let written = serde_json::to_string(&old).unwrap();
    assert!(!written.contains("unfinished"), "{written}");

    let track = r#"{"profile":"rust","status":"pass","unfinished":["clippy"]}"#;
    let back: Kept = serde_json::from_str(&serde_json::to_string(&kept(track)).unwrap()).unwrap();
    assert_eq!(back.gate.tracks[0].unfinished, ["clippy"]);
}
