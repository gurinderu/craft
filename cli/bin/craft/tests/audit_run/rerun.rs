#![expect(
    clippy::unwrap_used,
    reason = "test failures must fail the owning test"
)]
//! Every `craft audit run --run` drives the audit from then on: its answer, its report and its
//! `finished.json` name the latest command, with the flags it was given, even for an audit an
//! older binary started (realm @nick/craft, node #856).
use std::path::Path;
use std::process::Output;

use super::fixture::{Bench, read, stdout};

/// `craft audit run` on codex in `mode`, with `extra` after the bench's flags.
fn audit(b: &Bench, mode: &str, extra: &[&str]) -> Output {
    b.command("codex", mode).args(extra).output().unwrap()
}

/// The resume of the bench's run with `model`.
fn resume_with(b: &Bench, model: &str) -> String {
    format!(
        "craft audit run --backend codex --run '{}' --models '{model}' --host-bin '{}' --concurrency '1' --no-preflight",
        b.path("run").display(),
        b.path("host").display()
    )
}

/// The pass ended leaving a finding unjudged, every place saying how to resume naming `model`.
fn unjudged_naming(b: &Bench, out: &Output, model: &str) {
    b.expect(out, 1);
    let resume = resume_with(b, model);
    let said = stdout(out);
    assert!(said.contains(&format!("`{resume}`")), "{said}");
    let run = b.path("run");
    let finished = read(&run.join("finished.json"));
    assert_eq!(finished.get("resume"), Some(&resume.as_str().into()));
    let report = std::fs::read_to_string(run.join("report.md")).unwrap();
    assert!(report.contains(&format!("`{resume}`")), "{report}");
    assert!(!report.contains("craft audit submit"), "{report}");
}

#[test]
fn every_resume_names_the_command_that_ran_it_last() {
    let b = Bench::new();
    let (repo, run) = (b.path("repo"), b.path("run"));
    let start = |model| {
        let at = |p: &Path| p.display().to_string();
        let (repo, run) = (at(&repo), at(&run));
        audit(
            &b,
            "unjudged",
            &["--cwd", &repo, "--run-dir", &run, "--models", model],
        )
    };
    unjudged_naming(&b, &start("gpt-a"), "gpt-a");
    let run = run.display().to_string();
    let again = audit(&b, "unjudged", &["--run", &run, "--models", "gpt-b"]);
    unjudged_naming(&b, &again, "gpt-b");
    // An audit an older binary started kept no command: this one names its own.
    let file = b.path("run/state.json");
    let mut state = read(&file);
    state["args"].as_object_mut().unwrap().remove("driven");
    std::fs::write(&file, state.to_string()).unwrap();
    let third = audit(&b, "unjudged", &["--run", &run, "--models", "gpt-c"]);
    unjudged_naming(&b, &third, "gpt-c");
}
