//! `content/parity/recover-endings.json`: one example of each ending `craft <kind> recover` prints,
//! as it prints it, which the JavaScript reader (`integrations/shared/cli-step-recover.mjs`) is
//! held to by `integrations/shared/cli-step-recover.test.mjs`. Rewritten with
//! `CRAFT_UPDATE_PARITY=1 cargo test -p craft recover::tests::parity`, otherwise compared.

use std::path::{Path, PathBuf};

use anyhow::{Result, anyhow};
use serde_json::{Value, json};

use super::super::RecoverArgs;
use super::super::reviewed::ended as reviewed;
use super::super::stepped_run::{Steps, ended as stepped};
use super::review::{Fake, Unasked, args, status};
use crate::unfinished::Kind;

fn review(name: &str, f: &Fake, brief: bool) -> Value {
    let printed = reviewed(&args(false, Some("weekly"), brief), f, &Unasked).unwrap();
    json!({"name": name, "kind": "review", "printed": printed})
}

fn triage(name: &str, said: Result<Value>, refile: Result<Value>) -> Value {
    let said = RefCellOnce::new(said);
    let refile = RefCellOnce::new(refile);
    let status = |_: &Path| said.take();
    let again = |_: &Path| refile.take();
    let k = Steps {
        kind: Kind::Triage,
        status: &status,
        refiles: crate::run::unfiled,
        refile: &again,
        hold: &|run| Ok(craft_step::claude::lock::hold(run)?),
    };
    let a = RecoverArgs {
        run: "/tmp/run-t".into(),
        harness: true,
        limit: None,
        output_tokens: None,
    };
    let printed = stepped(&a, &k, &Unasked).unwrap();
    json!({"name": name, "kind": "triage", "printed": printed})
}

/// A value handed out once.
struct RefCellOnce<T>(std::cell::RefCell<Option<T>>);

impl<T> RefCellOnce<T> {
    fn new(v: T) -> Self {
        Self(std::cell::RefCell::new(Some(v)))
    }
    fn take(&self) -> T {
        self.0.borrow_mut().take().expect("asked once")
    }
}

fn finished(record: &str) -> Value {
    json!({"run": "/tmp/run-r", "done": true, "verdict": "Block", "line": "Block — 1 High",
        "report": "/tmp/run-r/report.md", "findings": [], "filing": {"record": record, "lost": []}})
}

fn brief() -> Value {
    json!({"run": "/tmp/run-r", "brief": true, "phase": "done", "round": 1, "done": true,
        "stopped": false, "verdict": "Block", "line": "Block — 1 High", "report": "/tmp/run-r/report.md",
        "filing": {"record": "filed", "kept": true, "pending": 0, "lost": []}})
}

/// A review held on the usage limit, as its brief status says it: its stop step kept, no verdict.
fn held() -> Value {
    json!({"run": "/tmp/run-r", "brief": true, "phase": "lenses", "round": 2, "done": false,
        "stopped": true, "stop": {"cause": "limit", "text": "usage limit reached (weekly)"},
        "filing": {"record": "filed", "kept": true, "pending": 0, "lost": []}})
}

fn cases() -> Vec<Value> {
    let refile_failed = Fake {
        status: Some(status(true, "failed", Some(&finished("failed")))),
        ..Fake::default()
    };
    let triage_done = json!({"run": "/tmp/run-t", "done": true, "planFile": "/tmp/run-t/plan.json", "filing": {"record": "failed"}});
    vec![
        review(
            "a review the binary finished",
            &Fake {
                status: Some(status(true, "filed", Some(&finished("filed")))),
                ..Fake::default()
            },
            false,
        ),
        review("a review whose refile failed", &refile_failed, false),
        review(
            "a review read in brief",
            &Fake {
                briefs: vec![brief()].into(),
                ..Fake::default()
            },
            true,
        ),
        review(
            "a review held stopped, read in brief",
            &Fake {
                briefs: vec![held()].into(),
                ..Fake::default()
            },
            true,
        ),
        review(
            "a review finished with no step kept",
            &Fake {
                status: Some(status(true, "none", None)),
                ..Fake::default()
            },
            false,
        ),
        review(
            "a review the binary did not finish",
            &Fake {
                status: Some(status(false, "none", None)),
                ..Fake::default()
            },
            false,
        ),
        review(
            "a review whose status cannot be read",
            &Fake::default(),
            false,
        ),
        triage(
            "a triage the binary finished",
            Ok(triage_done.clone()),
            Ok(
                json!({"run": "/tmp/run-t", "done": true, "planFile": "/tmp/run-t/plan.json", "filing": {"record": "filed"}}),
            ),
        ),
        triage(
            "a triage whose refile handed out work",
            Ok(triage_done),
            Ok(json!({"run": "/tmp/run-t", "done": false, "tasks": []})),
        ),
        triage(
            "a triage whose start a stop cut during its gate",
            Ok(json!({"run": "/tmp/run-t", "done": false, "phase": "validate", "gateCut": true})),
            Err(anyhow!("not asked")),
        ),
        triage(
            "a triage whose status cannot be read",
            Err(anyhow!("reading the run state: gone")),
            Err(anyhow!("not asked")),
        ),
    ]
}

fn file() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/parity/recover-endings.json")
}

#[test]
fn parity() {
    let got = json!({
        "note": "One example of each ending `craft <kind> recover` prints, as it prints it (cli/bin/craft/src/recover.rs). Written by `CRAFT_UPDATE_PARITY=1 cargo test -p craft recover::tests::parity`; read by integrations/shared/cli-step-recover.test.mjs.",
        "cases": cases(),
    });
    let text = format!("{}\n", serde_json::to_string_pretty(&got).unwrap());
    if std::env::var_os("CRAFT_UPDATE_PARITY").is_some_and(|v| v == "1") {
        std::fs::write(file(), text).unwrap();
        return;
    }
    let held = std::fs::read_to_string(file()).unwrap_or_default();
    assert_eq!(
        held,
        text,
        "{}: regenerate with CRAFT_UPDATE_PARITY=1 cargo test -p craft recover::tests::parity",
        file().display()
    );
}
