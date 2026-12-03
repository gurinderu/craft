//! The review's start tells its run the command that resolves the host binary where its tasks
//! start, and its resume lines then name that command (realm @nick/craft, node #856).

use std::sync::{Arc, Mutex};

use clap::Parser;
use serde_json::json;

use super::*;
use crate::run::RunArgs;
use crate::run::host_bin::tests::review_in;

#[derive(Parser)]
struct Cli {
    #[command(flatten)]
    run: RunArgs,
}

fn driven(host_bin: &str) -> Driven {
    Driven {
        backend: "codex".into(),
        flags: vec![("--host-bin".into(), host_bin.into())],
    }
}

/// The protocol of a start with the host binary `bin/codex` resolved in `/r`, and what it logs.
fn started() -> (InProcess, Arc<Mutex<Vec<String>>>) {
    let mut start = Cli::try_parse_from(["craft", "--backend", "codex"])
        .unwrap()
        .run
        .start;
    start.driven = Some(driven("/r/bin/codex"));
    let logged = Arc::new(Mutex::new(Vec::new()));
    let lines = Arc::clone(&logged);
    let proto = InProcess::new(start, "/p".into(), Some("bin/codex".into()), move |l| {
        lines.lock().unwrap().push(l.to_owned());
    });
    (proto, logged)
}

#[test]
fn a_start_laid_elsewhere_resumes_by_the_binary_found_there() {
    let run = tempfile::tempdir().unwrap();
    review_in(run.path());
    let (proto, logged) = started();
    let at = run.path().display().to_string();
    proto.tell(&json!({"run": at, "repo": "/r"}));
    assert_eq!(proto.driven(), Some(&driven("/r/bin/codex")));
    if cfg!(windows) {
        return;
    }
    proto.tell(&json!({"run": at, "repo": "/w"}));
    assert_eq!(proto.driven(), Some(&driven("/w/bin/codex")));
    assert_eq!(
        proto.again("/run"),
        "this command again, `craft review run --backend codex --run '/run' --host-bin '/w/bin/codex'`"
    );
    assert!(logged.lock().unwrap().is_empty());
}

#[test]
fn a_start_whose_run_cannot_be_told_says_so_and_keeps_its_command() {
    if cfg!(windows) {
        return;
    }
    let run = tempfile::tempdir().unwrap();
    let (proto, logged) = started();
    let at = run.path().display().to_string();
    proto.tell(&json!({"run": at, "repo": "/w"}));
    assert_eq!(proto.driven(), Some(&driven("/r/bin/codex")));
    let said = logged.lock().unwrap().join("\n");
    assert!(
        said.contains("could not be told which command drives it"),
        "{said}"
    );
}
