#![expect(
    clippy::unwrap_used,
    reason = "test failures must fail the owning test"
)]
//! A native triage stopped — the account's usage limit, a model the preflight saw refused — files
//! one INCOMPLETE record naming why, as a stopped review does, and a plain submit or a resume
//! afterwards files none beside it (realm @nick/craft, node #946).
use super::fixture::{Bench, read};
use craft_review::filing::{StopCause, UNFINISHED};
use serde_json::{Value, json};

/// The `notRun` of every INCOMPLETE record in the bench's run store.
pub fn incomplete(b: &Bench) -> Vec<Value> {
    std::fs::read_dir(b.path("home/.craft/runs"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .map(|p| read(&p))
        .filter(|r| r.get("verdict") == Some(&json!("INCOMPLETE")))
        .filter_map(|r| r.get("notRun").cloned())
        .collect()
}

/// `craft triage submit --run` on the bench's run, no answers given, with `extra`.
fn submit(b: &Bench, extra: &[&str]) -> std::process::Output {
    std::process::Command::new(env!("CARGO_BIN_EXE_craft"))
        .args(["triage", "submit", "--run"])
        .arg(b.path("run"))
        .args(extra)
        .env("HOME", b.path("home"))
        .env_remove("CRAFT_RUNS_DIR")
        .output()
        .unwrap()
}

#[test]
fn a_triage_stopped_on_the_usage_limit_files_one_incomplete_record_of_it() {
    let b = Bench::new();
    let out = b.start("codex", "limit");
    b.expect(&out, 1);
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(
        said.contains("The stop's INCOMPLETE record is in the run store."),
        "{said}"
    );
    let stop = json!([UNFINISHED, StopCause::Limit.note()]);
    assert_eq!(incomplete(&b), std::slice::from_ref(&stop));
    // The limit said again on the run it holds is that stop, filed already.
    let again = submit(&b, &["--limit", "You've hit your usage limit."]);
    assert!(again.status.success(), "{again:?}");
    assert_eq!(
        incomplete(&b),
        std::slice::from_ref(&stop),
        "{:?}",
        b.index()
    );
    let index = b.index().len();
    let plain = submit(&b, &[]);
    assert!(plain.status.success(), "{plain:?}");
    assert_eq!(b.index().len(), index, "a plain submit files nothing");
    b.expect(&b.resume("codex", "ok"), 0);
    assert_eq!(
        incomplete(&b),
        [stop],
        "the finished run files its own record"
    );
}

#[test]
fn a_triage_whose_model_the_preflight_saw_refused_files_one_incomplete_record_of_it() {
    let b = Bench::new();
    let script = std::fs::read_to_string(b.path("host")).unwrap();
    crate::common::write_executable(
        &b.path("host"),
        "#!/bin/sh\ncat > /dev/null\necho \"ERROR: The 'gpt-x' model is not supported when using Codex with a ChatGPT account.\" >&2\nexit 1\n",
    )
    .unwrap();
    let out = b
        .preflighted("codex", "ok")
        .arg("--repo")
        .arg(b.path("repo"))
        .arg("--report")
        .arg(b.path("report.md"))
        .arg("--run-dir")
        .arg(b.path("run"))
        .output()
        .unwrap();
    b.expect(&out, 1);
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(
        said.contains("The stop's INCOMPLETE record is in the run store."),
        "{said}"
    );
    let records = incomplete(&b);
    assert_eq!(records.len(), 1, "{records:?}");
    let lines = records[0].as_array().unwrap();
    assert_eq!(
        (&lines[0], &lines[1]),
        (&json!(UNFINISHED), &json!(StopCause::Host.note())),
        "{lines:?}"
    );
    assert!(
        lines[2]
            .as_str()
            .unwrap()
            .starts_with("preflight: Codex's own model was refused before any task ran"),
        "{lines:?}"
    );
    crate::common::write_executable(&b.path("host"), &script).unwrap();
    let plain = submit(&b, &[]);
    assert!(plain.status.success(), "{plain:?}");
    b.expect(&b.resume("codex", "ok"), 0);
    assert_eq!(incomplete(&b), records, "no second record of the stop");
}
