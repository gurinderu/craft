//! Fixtures the step-protocol tests share: a repository with a real git diff, and answers.
#![allow(dead_code, reason = "each test crate uses its own part of these")]
#![expect(
    clippy::unwrap_used,
    reason = "the fixture helpers fail the test loudly, like the tests they serve"
)]

pub mod after_incomplete;
pub mod allowed;
pub mod approved;
pub mod catalogue;
pub mod cbm;
pub mod commits;
pub mod consumers;
#[path = "../../../../test-support/exe.rs"]
pub mod exe;
pub mod flag;
pub mod markdown;
pub mod moved;
pub mod periodic;
pub mod post;
pub mod pr_gh;
#[path = "../../../../test-support/private_tmp.rs"]
pub mod private_tmp;
pub mod rebased;
pub mod remembered;
pub mod restart;
pub mod rounds;
pub mod topic;
pub mod workspace;

use std::path::Path;
use std::process::Command;

use craft_review::step::{self, StartOptions};
use serde_json::{Map, Value, json};

/// Git in `dir` under an identity of its own: a host may have none, and a merge needs one too.
pub fn git_in(dir: &Path) -> Command {
    let mut git = Command::new("git");
    git.arg("-C")
        .arg(dir)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.com")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.com");
    git
}

pub fn git(dir: &Path, args: &[&str]) {
    let ok = git_in(dir).args(args).output().unwrap();
    assert!(
        ok.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&ok.stderr)
    );
}

/// A repository whose `origin/main` is its first commit, with `src/lib.rs` filled after it: an
/// edit of a file the base already held, so it adds no module and the design lens stays out.
pub fn fixture(rust: bool) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    git(d, &["init", "-q", "-b", "main"]);
    std::fs::write(d.join("README.md"), "x\n").unwrap();
    if rust {
        std::fs::create_dir_all(d.join("src")).unwrap();
        std::fs::write(d.join("src/lib.rs"), "").unwrap();
    }
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "init"]);
    git(d, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    let (name, text) = if rust {
        ("lib.rs", "pub fn f() -> u8 { 1 }\n")
    } else {
        ("notes.txt", "y\n")
    };
    std::fs::create_dir_all(d.join("src")).unwrap();
    std::fs::write(d.join("src").join(name), text).unwrap();
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "feat: add f, which never fails"]);
    dir
}

pub fn opts(repo: &Path, run: &Path) -> StartOptions {
    StartOptions {
        cwd: repo.to_path_buf(),
        base: None,
        run_dir: run.join("run"),
        // The checkout's own delivery: the skills a task prompt names resolve to real files.
        craft_root: Some(
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../../integrations/claude-code"
            )
            .into(),
        ),
        craft_version: Some("9.9.9".into()),
        light: false,
        fresh: false,
        delta: false,
        full_every: 0,
        lens_agents: None,
        runs: None,
        strict: false,
        all_lenses: false,
        lenses: Vec::new(),
        lenses_unread: String::new(),
        allowed: None,
        allowed_unread: String::new(),
        allowed_from: None,
        allowed_from_unread: String::new(),
        project: craft_review::project::properties::Properties::new(),
        project_unread: String::new(),
        prior_decisions: None,
        recall: false,
        recall_degraded: None,
        sources: None,
        gate: None,
        gate_from: None,
        mutants: None,
        extra_lenses: None,
        // The fixture repository is the session's project, so a light pass discovers its agents.
        session: Some(repo.to_path_buf()),
        unit_scope: false,
        path: None,
        comment: false,
        optional: None,
        nested: false,
        pr: None,
        chain_gh: None,
        worktrees: None,
        runtime: None,
        models: None,
        driven: None,
        cancel: craft_review::cancel::Cancel::default(),
    }
}

pub fn answers(pairs: Value) -> Map<String, Value> {
    serde_json::from_value(pairs).unwrap()
}

pub fn finding(severity: &str, line: u32) -> Value {
    titled(severity, line, &format!("bad at {line}"))
}

/// A finding at `src/lib.rs:<line>` titled `title`.
pub fn titled(severity: &str, line: u32, title: &str) -> Value {
    json!({
        "severity": severity, "title": title, "file": "src/lib.rs", "line": line,
        "why": "wrong", "fix": "fix it", "blastRadius": "", "source": "intent", "ruleId": "",
        "whereChecked": "", "harmLevel": "intent-unmet", "harm": "callers get 1"
    })
}

pub fn verdict(refuted: bool) -> Value {
    json!({"refuted": refuted, "citedLineMatches": true, "reachable": true, "premiseSupported": true, "behaviourIntended": false, "narrowEdgeCase": false, "testStrengthOnly": false, "harmSupported": false, "confirmedHarmLevel": "none", "reason": "seen"})
}

pub fn ids(step: &Value) -> Vec<String> {
    step["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_str().unwrap().to_owned())
        .collect()
}

/// The prompt file a task of `step` names, read.
pub fn prompt_of(task: &Value) -> String {
    std::fs::read_to_string(task["promptFile"].as_str().unwrap()).unwrap()
}

/// Fails, naming the missing piece, unless `text` holds every one of `wants`.
#[track_caller]
pub fn assert_contains_all(text: &str, wants: &[&str]) {
    for want in wants {
        assert!(text.contains(want), "{want}: {text}");
    }
}

/// Writes `answer` where the task of `step` with `id` wants it, as its agent would.
pub fn write_answer(step: &Value, id: &str, answer: &str) {
    let task = step["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == json!(id))
        .unwrap();
    let path = Path::new(task["answerFile"].as_str().unwrap());
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, answer).unwrap();
}

/// Grows the fixture's change to the `size` the binary counts (realm @nick/craft, node #655) with
/// comment lines amended into its last commit, which no lens signal reads: a medium one in its
/// file, under the lines that make a file large; a large one in a test file, which no signal reads.
pub fn sized(dir: &Path, size: &str) {
    let (file, lines) = match size {
        "medium" => (
            ["src/lib.rs", "src/notes.txt"]
                .into_iter()
                .map(|f| dir.join(f))
                .find(|f| f.is_file())
                .unwrap(),
            100,
        ),
        "large" => (dir.join("tests/sized.rs"), 450),
        _ => return,
    };
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let mut text = std::fs::read_to_string(&file).unwrap_or_default();
    let mark = if file.extension().is_some_and(|e| e == "rs") {
        "//"
    } else {
        "#"
    };
    for i in 0..lines {
        text.push_str(&format!("{mark} note {i}\n"));
    }
    std::fs::write(&file, text).unwrap();
    git(dir, &["add", "."]);
    git(dir, &["commit", "-q", "--amend", "--no-edit"]);
}

/// A scout's answer: `size`, the picks `lenses`, not security-sensitive, one repository rule file.
pub fn scout(size: &str, lenses: &[&str]) -> Value {
    json!({"sizeBucket": size, "lenses": lenses, "isLibrary": false, "securitySensitive": false,
           "intent": "add f, which never fails", "churn": ["src/lib.rs"], "repoRules": ["AGENTS.md"], "notes": "n"})
}

/// A lens's answer of `findings`, setting nothing aside, every rubric a lens may be shown read.
pub fn lens(name: &str, findings: &[Value]) -> Value {
    let read = [
        "rubric/SKILL",
        "rust-review/concurrency",
        "rust-review/performance",
        "rust-review/unsafe",
    ]
    .map(|f| format!("/plugin/skills/{f}.md"));
    json!({"lens": name, "findings": findings, "setAside": [], "rubricRead": read})
}

/// Past the completeness critic a large or security-sensitive plan asks: each critic answers that
/// coverage is complete, so the run goes on as it would without one.
pub fn past_critic(run: &Path, s: Value) -> Value {
    let critics: Map<String, Value> = ids_of(&s)
        .into_iter()
        .filter(|id| ["critic-rust", "critic-nix", "critic-general"].contains(&id.as_str()))
        .map(|id| {
            (
                id,
                json!({"missingLenses": [], "notes": "coverage complete"}),
            )
        })
        .collect();
    if critics.is_empty() {
        return s;
    }
    step::submit(run, Some(&critics)).unwrap()
}

/// The ids of a step's pending tasks; none on a finished step.
fn ids_of(step: &Value) -> Vec<String> {
    step.get("tasks")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|t| t.get("id").and_then(Value::as_str))
        .map(str::to_owned)
        .collect()
}

/// Drives the run in `run` from step `s` to its end, each scout answering a small plan picking
/// nothing, each critic that coverage is complete and each lens that it found nothing: the
/// finished step.
pub fn finish(run: &Path, mut s: Value) -> Value {
    while s.get("done") == Some(&json!(false)) {
        let answers: Map<String, Value> = ids_of(&s)
            .into_iter()
            .map(|id| {
                let a = if id.starts_with("scout-") {
                    scout("small", &[])
                } else if id.starts_with("critic-") {
                    json!({"missingLenses": [], "notes": "coverage complete"})
                } else {
                    lens(&id, &[])
                };
                (id, a)
            })
            .collect();
        s = step::submit(run, Some(&answers)).unwrap();
    }
    s
}

/// Submits `pairs` (answers by task id) to the run in `run`.
pub fn submit(run: &Path, pairs: Value) -> Value {
    step::submit(run, Some(&answers(pairs))).unwrap()
}

/// Starts a run over `repo` and answers its scout with a small plan picking `errors`: the lenses
/// `errors`, `intent` and `tests`, one round. Returns the run directory and the lens step.
pub fn small_run(repo: &Path, out: &Path) -> (std::path::PathBuf, Value) {
    let run = out.join("run");
    step::start(&opts(repo, out)).unwrap();
    let s = submit(&run, json!({"scout-rust": scout("small", &["errors"])}));
    assert_eq!(
        ids(&s),
        [
            "lens-rust-errors-r1",
            "lens-rust-correctness-r1",
            "lens-rust-intent-r1",
            "lens-rust-tests-r1"
        ]
    );
    (run, s)
}
