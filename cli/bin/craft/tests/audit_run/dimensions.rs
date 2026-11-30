#![expect(
    clippy::unwrap_used,
    reason = "fixture failures must fail the owning test"
)]
//! The dimensions through `craft audit run` (realm @nick/craft, node #774): the code graph a
//! stand-in `codebase-memory-mcp` on PATH answers given to them in their prompts, or why there is
//! none; one whose agent died NOT RUN, holding the verdict until a resume runs it; one that said
//! it could not run named in its own words; `--no-dimensions` running none; a Rust track adding
//! the Rust dimensions on their agents.
use std::path::Path;
use std::process::{Command, Output};

use serde_json::Value;

use super::fixture::{Bench, read, result, stdout};

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.com")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.com")
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
}

/// The bench's repository with `files` beside its Python one, committed: the graph's index is
/// held to the checkout's HEAD.
fn repo(b: &Bench, files: &[(&str, &str)]) {
    let repo = b.path("repo");
    for (f, text) in files {
        let at = repo.join(f);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, text).unwrap();
    }
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-qm", "init"]);
}

/// A stand-in `codebase-memory-mcp` under `graph/`, ready at the bench's repository, its calls
/// question answered by `calls` and its functions question by `defined` (shell).
fn graph(b: &Bench, calls: &str, defined: &str) {
    let dir = b.path("graph");
    std::fs::create_dir_all(&dir).unwrap();
    let root = b.path("repo").canonicalize().unwrap();
    let script = format!(
        "#!/bin/sh\ncase \"$3\" in\n list_projects) echo '{{\"projects\":[]}}';;\n index_repository) echo '{{\"status\":\"indexed\"}}';;\n index_status) echo '{{\"status\":\"ready\",\"indexed_at\":\"2099-01-01T00:00:00Z\",\"root_path\":\"{}\"}}';;\n query_graph) case \"$4\" in *CALLS*) {calls};; *) {defined};; esac;;\nesac\n",
        root.display()
    );
    crate::common::write_executable(&dir.join("codebase-memory-mcp"), &script).unwrap();
}

/// `craft audit run` over the bench with no gate, the stand-in graph first on PATH when `graphed`.
fn run(b: &Bench, dim: &str, graphed: bool, extra: &[&str]) -> Output {
    let mut c = b.command("codex", "ok");
    if graphed {
        let path = format!(
            "{}:{}",
            b.path("graph").display(),
            std::env::var("PATH").unwrap_or_default()
        );
        c.env_remove("CRAFT_CODE_GRAPH").env("PATH", path);
    }
    c.env("DIM", dim)
        .arg("--cwd")
        .arg(b.path("repo"))
        .arg("--run-dir")
        .arg(b.path("run"))
        .arg("--no-gate")
        .args(extra)
        .output()
        .unwrap()
}

/// The prompt each dimension's agent was handed, by name, with the agent it was named for.
fn prompts(b: &Bench) -> Vec<(String, Value, String)> {
    let text = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap().to_owned();
    std::fs::read_to_string(b.path("dimension-prompts"))
        .unwrap_or_default()
        .lines()
        .map(|l| {
            let v: Value = serde_json::from_str(l).unwrap();
            let agent = v.get("agent").cloned().unwrap_or(Value::Null);
            (text(&v, "name"), agent, text(&v, "prompt"))
        })
        .collect()
}

fn prompt_of(b: &Bench, name: &str) -> String {
    let found = prompts(b).into_iter().find(|(n, _, _)| n == name);
    found.map(|(_, _, p)| p).unwrap()
}

const CALLS: &str = r#"echo '{"rows":[["run","lib/core.py","1","app/main.py","3"],["helper","app/main.py","1","lib/core.py","1"]]}'"#;
const DEFINED: &str = r#"echo '{"rows":[["run","lib/core.py","1"],["helper","app/main.py","1"],["orphan","lib/core.py","9"]]}'"#;

#[test]
fn the_graph_a_stand_in_answers_reaches_the_dimensions_prompts_bounded_to_the_audited_files() {
    let b = Bench::new();
    repo(
        &b,
        &[
            ("lib/core.py", "def run(): pass\n"),
            ("app/main.py", "def helper(): pass\n"),
        ],
    );
    graph(&b, CALLS, DEFINED);
    let out = run(&b, "ok", true, &[]);
    b.expect(&out, 0);
    assert_eq!(result(&out)["verdict"], "Approve");
    let arch = prompt_of(&b, "architecture");
    assert!(
        arch.contains("CODE GRAPH: craft read codebase-memory-mcp's index"),
        "{arch}"
    );
    assert!(arch.contains("`app` → `lib`: 3 call(s)"), "{arch}");
    assert!(
        arch.contains("1 set(s) of directories each reaching every other"),
        "{arch}"
    );
    let dead = prompt_of(&b, "dead-code");
    assert!(dead.contains("- `orphan` — lib/core.py:9"), "{dead}");
    assert!(
        dead.contains("invisible") || dead.contains("passed by value"),
        "{dead}"
    );
    let health = prompt_of(&b, "test-health");
    assert!(
        health.contains("0 have a caller in a test file and 3 have none"),
        "{health}"
    );
    assert!(!prompt_of(&b, "duplication").contains("CODE GRAPH"));
    let report = std::fs::read_to_string(b.path("run/report.md")).unwrap();
    assert!(
        report.contains("## Dimensions\n\n- architecture: ran, 0 finding(s)"),
        "{report}"
    );
}

#[test]
fn without_the_graph_or_when_its_questions_fail_each_prompt_says_so() {
    let b = Bench::new();
    repo(&b, &[("lib/core.py", "def run(): pass\n")]);
    let out = run(&b, "ok", false, &[]);
    b.expect(&out, 0);
    let arch = prompt_of(&b, "architecture");
    assert!(
        arch.contains("CODE GRAPH: none — the review profile names no code graph"),
        "{arch}"
    );
    assert!(
        arch.contains("say in `evidence` that no graph was given"),
        "{arch}"
    );

    let failing = Bench::new();
    repo(&failing, &[("lib/core.py", "def run(): pass\n")]);
    graph(&failing, r#"echo '{"error":"boom"}'"#, DEFINED);
    let out = run(&failing, "ok", true, &[]);
    failing.expect(&out, 0);
    let arch = prompt_of(&failing, "architecture");
    assert!(
        arch.contains("The graph's calls could not be read: query_graph: boom."),
        "{arch}"
    );
}

#[test]
fn a_dimension_whose_agent_died_is_not_run_and_holds_the_verdict_until_a_resume_runs_it() {
    let b = Bench::new();
    let out = run(&b, "die", false, &[]);
    b.expect(&out, 1);
    let event = result(&out);
    assert_eq!(event["verdict"], "Warning (INCOMPLETE)", "{event}");
    let said = stdout(&out);
    assert!(said.contains("The audit is INCOMPLETE."), "{said}");
    assert!(
        said.contains("Dimensions NOT RUN:\n- architecture: NOT RUN (its agent gave no answer"),
        "{said}"
    );
    let rec = read(&b.path("run/record.json"));
    let not_run = rec["notRun"].as_array().unwrap();
    assert!(
        not_run.contains(&"audit:dimension:architecture".into()),
        "{rec}"
    );
    let before = b.calls().len();
    let out = b
        .command("codex", "ok")
        .env("DIM", "ok")
        .arg("--run")
        .arg(b.path("run"))
        .output()
        .unwrap();
    b.expect(&out, 0);
    assert_eq!(result(&out)["verdict"], "Approve");
    let resumed = &b.calls()[before..];
    assert_eq!(
        resumed.len(),
        4,
        "only the four dimensions are bought again"
    );
    assert!(resumed.iter().all(|c| c["kind"] == "dimension"));
    assert_eq!(b.index().len(), 2, "a record per pass");
}

#[test]
fn a_dimension_that_said_it_could_not_run_names_what_was_missing() {
    let b = Bench::new();
    let out = run(&b, "blocked", false, &[]);
    b.expect(&out, 0);
    let report = std::fs::read_to_string(b.path("run/report.md")).unwrap();
    assert!(
        report.contains(
            "- architecture: NOT RUN (it said it could not run: cargo-audit not installed)"
        ),
        "{report}"
    );
    assert!(report.contains("**Warning**"), "{report}");
    let before = b.calls().len();
    let again = b
        .command("codex", "ok")
        .arg("--run")
        .arg(b.path("run"))
        .output()
        .unwrap();
    b.expect(&again, 0);
    assert_eq!(result(&again)["verdict"], "Warning");
    assert_eq!(b.calls().len(), before, "unavailable tools are not retried");
}

#[test]
fn an_incomplete_dimension_keeps_its_independently_verified_block() {
    let b = Bench::new();
    let out = run(&b, "partial", false, &[]);
    b.expect(&out, 1);
    assert_eq!(result(&out)["verdict"], "Block (INCOMPLETE)");
    assert!(b.calls().iter().any(|c| c["kind"] == "verify"));
    let report = std::fs::read_to_string(b.path("run/report.md")).unwrap();
    assert!(report.contains("**High** `tool.py:1`"), "{report}");
    assert!(
        report.contains("architecture: NOT RUN (INCOMPLETE: installed rubric not read:"),
        "{report}"
    );
    let rec = read(&b.path("run/record.json"));
    assert_eq!(rec["verdict"], "Block (INCOMPLETE)");
    assert_eq!(
        rec["notRun"],
        serde_json::json!(["audit:dimension:architecture"])
    );
    assert_eq!(rec["audit"]["tiers"]["confirmed"], 1);
    for dim in rec["audit"]["dimensions"].as_array().unwrap() {
        if dim["name"] != "architecture" {
            assert_eq!(dim["status"], "ran", "{dim}");
        }
    }
}

#[test]
fn no_dimensions_runs_none_and_names_each_skipped() {
    let b = Bench::new();
    let out = run(&b, "die", false, &["--no-dimensions"]);
    b.expect(&out, 0);
    assert_eq!(result(&out)["verdict"], "Approve");
    assert!(b.calls().iter().all(|c| c["kind"] != "dimension"));
    let rec = read(&b.path("run/record.json"));
    assert!(
        rec["notRun"]
            .as_array()
            .unwrap()
            .contains(&"audit:dimensions-skipped".into()),
        "{rec}"
    );
    let report = std::fs::read_to_string(b.path("run/report.md")).unwrap();
    assert!(
        report.contains("- architecture: NOT RUN (skipped on request (`--no-dimensions`))"),
        "{report}"
    );
    let again = b
        .command("codex", "ok")
        .arg("--run")
        .arg(b.path("run"))
        .arg("--no-dimensions")
        .output()
        .unwrap();
    b.expect(&again, 2);
}

#[test]
fn a_rust_track_adds_the_rust_dimensions_on_their_agents_and_its_finding_is_verified() {
    let b = Bench::new();
    let manifest = "[package]\nname = \"p\"\nversion = \"0.1.0\"\npublish = false\n";
    repo(
        &b,
        &[("Cargo.toml", manifest), ("src/lib.rs", "pub fn f() {}\n")],
    );
    let out = run(&b, "medium", false, &[]);
    b.expect(&out, 0);
    let names: Vec<String> = prompts(&b).into_iter().map(|(n, _, _)| n).collect();
    for d in [
        "rust-security",
        "rust-deps",
        "rust-unused-crates",
        "rust-crate-decomposition",
    ] {
        assert!(names.contains(&d.to_owned()), "{d}: {names:?}");
    }
    assert!(!names.contains(&"rust-miri".to_owned()), "{names:?}");
    let agent = |n: &str| prompts(&b).into_iter().find(|(x, _, _)| x == n).unwrap().1;
    assert_eq!(agent("rust-security"), "rust-security-scanner");
    assert_eq!(
        agent("rust-crate-decomposition"),
        "rust-architecture-reviewer"
    );
    assert!(
        b.calls().iter().any(|c| c["kind"] == "verify"),
        "the dimension's Medium is verified"
    );
    let report = std::fs::read_to_string(b.path("run/report.md")).unwrap();
    assert!(report.contains("- rust-semver: not needed"), "{report}");
    assert!(
        report.contains("(architecture)"),
        "the finding names its dimension: {report}"
    );
}
