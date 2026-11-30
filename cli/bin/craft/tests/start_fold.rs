//! A review stopped before the binary finished it — its start recovered through status, its driver
//! the Claude Code one — has its INCOMPLETE record filed by `craft review unfinished` from its run
//! directory; the run's later resume files its own record, and the freshly built CLI reads the two
//! as one run (realm @nick/craft, nodes #761, #768, #551). Git is a CI prerequisite.
#![expect(
    clippy::unwrap_used,
    reason = "the fixture fails the test loudly, like the tests it serves"
)]

use std::path::Path;
use std::process::Command;

use serde_json::{Value, json};

fn craft(home: &Path, args: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_craft"))
        .args(args)
        .env("HOME", home)
        .env_remove("CLAUDE_PLUGIN_ROOT")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

fn git(repo: &Path, args: &[&str]) {
    let ok = Command::new("git")
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .current_dir(repo)
        .status()
        .unwrap();
    assert!(ok.success(), "git {args:?}");
}

#[test]
fn a_recovered_starts_fallback_record_folds_into_its_resumes_record() {
    let home = tempfile::tempdir().unwrap();
    let (repo, run) = (home.path().join("repo"), home.path().join("run"));
    std::fs::create_dir_all(&repo).unwrap();
    std::fs::create_dir_all(&run).unwrap();
    git(&repo, &["init", "-q", "-b", "feat/x"]);
    std::fs::write(repo.join("lib.rs"), "pub fn f() {}\n").unwrap();
    git(&repo, &["add", "lib.rs"]);
    git(&repo, &["commit", "-q", "-m", "a"]);
    let store = home.path().join(".craft/runs");
    let w = craft_review::filing::StoreWriter {
        store: Some(store.clone()),
    };
    // The start the binary made: its telemetry opened, its state kept.
    std::fs::write(run.join("state.json"), "{}").unwrap();
    let ctx = craft_review::filing::Ctx {
        repo: repo.display().to_string(),
        root: Some(String::new()),
        craft_version: env!("CARGO_PKG_VERSION").into(),
        ..craft_review::filing::Ctx::default()
    };
    let step = json!({"run": run, "done": false, "tasks": [], "phase": "verify"});
    craft_review::filing::open(&run, ctx, "", &step, &w);
    let run_arg = run.display().to_string();
    let said = craft(
        home.path(),
        &[
            "review",
            "unfinished",
            "--run",
            &run_arg,
            "--cause",
            "harness",
        ],
    );
    let said: Value = serde_json::from_str(&said).unwrap();
    assert_eq!(said["filed"], json!(true), "{said}");
    // The resume finishes the run and files its record, naming the same run.
    let finished = json!({"repo": repo.display().to_string(), "craftVersion": env!("CARGO_PKG_VERSION"),
        "step": {"run": run_arg, "done": true, "report": format!("{run_arg}/report.md"), "verdict": "Block",
            "line": "Block", "base": "origin/main", "findings": [], "notRun": []}});
    let env = craft_store::adapter::Env {
        store: store.clone(),
        craft_commit: None,
        now: craft_store::time::now_ms(),
    };
    let filed = craft_store::answer("finalize", &finished, &env).unwrap();
    assert_eq!(filed["ok"], json!(true), "{filed}");
    let store_arg = store.display().to_string();
    assert!(craft(home.path(), &["runs", "check", "--store", &store_arg]).contains("clean"));
    let stats = craft(
        home.path(),
        &["runs", "stats", "--store", &store_arg, "--json"],
    );
    let rows: Vec<Value> = stats
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(rows.len(), 1, "{stats}");
    let tally = &rows[0]["tally"];
    assert_eq!(
        tally["runs"], 1,
        "one run, its stopped part folded: {stats}"
    );
    assert_eq!(tally["verdicts"]["incomplete"], 0, "{stats}");
    assert_eq!(tally["verdicts"]["block"], 1, "{stats}");
}
