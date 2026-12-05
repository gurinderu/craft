//! A finding of one check over several profiles' parts is the profile's whose part holds its file
//! (realm @nick/craft, node #845), through the round's end: each profile's track judged by what
//! its own files held, each finding pooled under it.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers are steps of the test, failing loudly like it"
)]

mod common;

use std::path::{Path, PathBuf};

use common::{git, ids, lens, scout, submit, titled};
use craft_review::step;
use serde_json::{Value, json};

/// A repository whose `origin/main` is its first commit, with `files` added after it, each holding
/// `text`.
fn repo(files: &[&str], text: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    git(d, &["init", "-q", "-b", "main"]);
    std::fs::write(d.join("README.md"), "x\n").unwrap();
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "init"]);
    git(d, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    for f in files {
        let path = d.join(f);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "feat: price the cart"]);
    dir
}

/// The task of `step` with `id`.
fn task<'a>(step: &'a Value, id: &str) -> &'a Value {
    step["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == json!(id))
        .unwrap()
}

/// A Rust and a TypeScript file, each medium by the lines the binary counts (realm @nick/craft,
/// node #655), so each profile plans a second round of `correctness`, a lens they share and neither
/// limits to one round. The run starts in the repository's directory `from`, its top when empty.
fn mixed(out: &Path, from: &str) -> (tempfile::TempDir, PathBuf, Value) {
    let lines = "// note\n".repeat(100);
    let repo = repo(&["src/lib.rs", "web/app.ts"], &lines);
    let mut opts = common::opts(repo.path(), out);
    opts.cwd = repo.path().join(from);
    step::start(&opts).unwrap();
    let run = out.join("run");
    let s = submit(
        &run,
        json!({"scout-rust": scout("medium", &["correctness"]), "scout-general": scout("medium", &["correctness"])}),
    );
    assert_eq!(
        task(&s, "lens-rust-correctness-r1")["label"],
        json!("lens:rust+general:correctness r1"),
        "one check of the lens over both parts"
    );
    (repo, run, s)
}

/// A finding at `file:1` titled `title`.
fn at(file: &str, title: &str) -> Value {
    at_line(file, 1, title)
}

/// A finding at `file:line` titled `title`.
fn at_line(file: &str, line: u32, title: &str) -> Value {
    let mut f = titled("High", line, title);
    if let Some(o) = f.as_object_mut() {
        o.insert("file".into(), json!(file));
    }
    f
}

/// The shared check's findings: one in each profile's file, the TypeScript one spelled from the
/// repository's top as an agent may write it.
fn found(id: &str) -> Vec<Value> {
    if id == "lens-rust-correctness-r1" {
        vec![
            at("src/lib.rs", "rounds a price down"),
            at("./web/app.ts", "sums prices as floats"),
        ]
    } else {
        Vec::new()
    }
}

/// Each finding's title in `findings` with the profile it was taken under.
fn profiles(findings: &Value) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = findings
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f["title"].as_str().unwrap().to_owned(),
                f["profile"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    out.sort();
    out
}

fn state(run: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(run.join("state.json")).unwrap()).unwrap()
}

fn owned() -> Vec<(String, String)> {
    vec![
        ("rounds a price down".into(), "rust".into()),
        ("sums prices as floats".into(), "general".into()),
    ]
}

#[test]
fn a_shared_checks_findings_go_to_each_profile_whose_file_holds_them_and_each_runs_again() {
    let out = tempfile::tempdir().unwrap();
    let (_repo, run, s) = mixed(out.path(), "");
    let answers: serde_json::Map<String, Value> = ids(&s)
        .into_iter()
        .map(|id| {
            let a = lens(&id, &found(&id));
            (id, a)
        })
        .collect();
    let s = submit(&run, Value::Object(answers));
    assert_eq!(profiles(&state(&run)["rounds"]["pool"]), owned());
    assert_eq!(ids(&s), ["lens-rust-correctness-r2"], "{s}");
    assert_eq!(
        task(&s, "lens-rust-correctness-r2")["label"],
        json!("lens:rust+general:correctness r2"),
        "each profile's part held something new: the check runs again for both"
    );
    submit(
        &run,
        json!({"lens-rust-correctness-r2": lens("correctness", &[])}),
    );
    let s = submit(&run, json!({"dedup-rust-general": {"groups": []}}));
    for (title, rust) in [
        ("rounds a price down", true),
        ("sums prices as floats", false),
    ] {
        let p = ids(&s)
            .iter()
            .map(|id| common::prompt_of(task(&s, id)))
            .find(|p| p.contains(&format!("] {title}")))
            .unwrap();
        assert_eq!(
            p.contains("rust-review skill's fp-rules.md"),
            rust,
            "{title} is verified under its own profile: {p}"
        );
    }
}

/// The first round of the run in `out` started in `from`, the shared check answering with
/// `findings` (each made by `at` from the repository's canonical top) and every other lens with
/// none; the pool's findings by profile, and the next step.
fn first_round(
    out: &Path,
    from: &str,
    findings: &dyn Fn(&str) -> Vec<Value>,
) -> (Vec<(String, String)>, Value) {
    let (repo, run, s) = mixed(out, from);
    let top = std::fs::canonicalize(repo.path()).unwrap();
    let found = findings(&top.display().to_string());
    let answers: serde_json::Map<String, Value> = ids(&s)
        .into_iter()
        .map(|id| {
            let mine = id == "lens-rust-correctness-r1";
            let a = lens(&id, if mine { &found } else { &[] });
            (id, a)
        })
        .collect();
    let s = submit(&run, Value::Object(answers));
    (profiles(state(&run).pointer("/rounds/pool").unwrap()), s)
}

/// The second round runs the shared check again for both profiles.
fn both_again(s: &Value) {
    assert_eq!(
        task(s, "lens-rust-correctness-r2")["label"],
        json!("lens:rust+general:correctness r2"),
        "{s}"
    );
}

#[test]
fn a_run_started_at_the_top_reads_an_absolute_path_from_the_top() {
    let out = tempfile::tempdir().unwrap();
    let (pool, s) = first_round(out.path(), "", &|top| {
        vec![
            at(&format!("{top}/src/lib.rs"), "rounds a price down"),
            at(&format!("{top}/web/app.ts"), "sums prices as floats"),
        ]
    });
    assert_eq!(pool, owned());
    both_again(&s);
}

#[test]
fn a_run_started_below_the_top_reads_an_absolute_path_from_the_top() {
    let out = tempfile::tempdir().unwrap();
    let (pool, s) = first_round(out.path(), "web", &|top| {
        vec![
            at(&format!("{top}/src/lib.rs"), "rounds a price down"),
            at(&format!("{top}/web/app.ts"), "sums prices as floats"),
        ]
    });
    assert_eq!(pool, owned());
    both_again(&s);
}

/// The prompt tells the agents every path is relative to the directory the run started in: a
/// relative path is read from there first, then, as git prints it, from the top.
#[test]
fn a_run_started_below_the_top_reads_a_relative_path_from_there_then_from_the_top() {
    let out = tempfile::tempdir().unwrap();
    let (pool, s) = first_round(out.path(), "web", &|_| {
        vec![
            at("src/lib.rs", "rounds a price down"),
            at("./app.ts", "sums prices as floats"),
            at_line("web/app.ts", 2, "sums prices as floats, said from the top"),
            at_line("app.ts", 3, "sums prices as floats, said bare"),
        ]
    });
    let general = |t: &str| (t.to_owned(), "general".to_owned());
    assert_eq!(
        pool,
        [
            ("rounds a price down".to_owned(), "rust".to_owned()),
            general("sums prices as floats"),
            general("sums prices as floats, said bare"),
            general("sums prices as floats, said from the top"),
        ]
    );
    both_again(&s);
}
