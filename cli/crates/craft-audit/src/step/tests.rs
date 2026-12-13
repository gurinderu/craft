//! The audit's steps end to end over a scratch repository, a host's answers written into the
//! answer files and the store's writer faked.

mod budget;
mod dimensions;
mod driven;
mod ending;
mod halt;
mod kept;
mod late;
mod ledger;
mod lifecycle;
mod memory;
mod passes;
mod plain;
mod refile;
mod rubric;
mod told;
mod unjudged;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::process::Command;

use craft_review::filing::{Call, WriteError, Writer};
use serde_json::{Value, json};

use super::{Said, StartOptions, start, submit};
use crate::state::{Args, Recording};

pub(super) const RESUME: Said<'static> = Said {
    degraded: &[],
    limit: None,
    resume: true,
    abandoned: &[],
    craft_root: None,
    host_errors: &[],
};

/// A store writer that keeps each request and answers as told.
#[derive(Default)]
pub(super) struct Fake {
    pub calls: RefCell<Vec<Value>>,
    pub refuse: RefCell<bool>,
    /// What a refusal says, when not the read-only store's words.
    pub refusal: RefCell<Option<String>>,
}

impl Writer for Fake {
    fn write(&self, call: &Call<'_>) -> Result<Value, WriteError> {
        let (kept, mut request) = (super::filing::read(call.run), call.request.clone());
        request["keptAtWrite"] = json!(kept.as_ref().map(|f| &f.record));
        request["lostAtWrite"] = json!(kept.map(|f| f.lost).unwrap_or_default());
        let report = std::fs::read_to_string(super::report_path(call.run)).ok();
        request["atWrite"] = json!({
            "report": report.is_some(),
            "banner": report.and_then(|r| r.lines().find(|l| l.starts_with("> **Not filed**")).map(str::to_owned)),
            "record": super::record_path(call.run).is_file(),
            "unread": super::unread_path(call.run).is_file(),
            "unverified": super::unverified_path(call.run).is_file(),
        });
        self.calls.borrow_mut().push(request);
        if *self.refuse.borrow() {
            let reason = self.refusal.borrow().clone();
            let reason = reason.as_deref().unwrap_or("the store is read-only");
            return Ok(json!({"ok": false, "reason": reason, "file": ""}));
        }
        Ok(json!({"ok": true, "reason": "", "file": "/store/audit.json"}))
    }
}

pub(super) struct Scratch {
    _dir: tempfile::TempDir,
    pub repo: PathBuf,
    pub run: PathBuf,
}

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// A repository tracking `files`, each `bytes` long.
pub(super) fn scratch(files: &[&str]) -> Scratch {
    let d = tempfile::tempdir().unwrap();
    let repo = d.path().join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-q"]);
    for f in files {
        let at = repo.join(f);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, "x = 1\n").unwrap();
    }
    git(&repo, &["add", "-A"]);
    let run = d.path().join("run");
    Scratch { _dir: d, repo, run }
}

pub(super) fn args(lens_agents: Option<usize>) -> Args {
    Args {
        no_recall: true,
        batch_bytes: 10,
        lens_agents,
        craft_version: "9.9.9".into(),
        craft_root: Some(format!("{}/../../..", env!("CARGO_MANIFEST_DIR"))),
        record: Some(Recording::default()),
        ..Args::default()
    }
}

pub(super) fn open(s: &Scratch, args: Args, w: &dyn Writer) -> Value {
    let opts = StartOptions {
        dimensions: None,
        cwd: s.repo.clone(),
        run_dir: s.run.clone(),
        args,
        // Asked, on a PATH holding no tool: a gated profile's gate runs and finds nothing to gate.
        gate: Some(craft_review::gate::GateSetup {
            path: Some(std::ffi::OsString::new()),
            ..craft_review::gate::GateSetup::default()
        }),
    };
    start(&opts, w).unwrap()
}

pub(super) fn ids(step: &Value) -> Vec<String> {
    step["tasks"]
        .as_array()
        .map(|t| {
            t.iter()
                .map(|t| t["id"].as_str().unwrap().to_owned())
                .collect()
        })
        .unwrap_or_default()
}

/// Writes `answer` as task `id`'s answer file.
pub(super) fn answer(run: &Path, id: &str, answer: &Value) {
    let mut answer = answer.clone();
    if answer.get("rubricRead").is_none() {
        let state = crate::state::load(run).unwrap();
        let task = state.tasks.iter().find(|t| t.id == id).unwrap();
        // This scripted host reads the installed files before attesting; explicit evidence is
        // kept as given so refusal tests can submit absent or substituted paths.
        for path in &task.marks.rubric_files {
            std::fs::read_to_string(path).unwrap();
        }
        if task.schema["properties"].get("rubricRead").is_some() {
            answer["rubricRead"] = json!(task.marks.rubric_files);
        }
    }
    std::fs::write(
        run.join("answers").join(format!("{id}.json")),
        answer.to_string(),
    )
    .unwrap();
}

/// A lens's answer with `findings`.
pub(super) fn found(findings: &[Value]) -> Value {
    json!({"lens": "l", "findings": findings})
}

pub(super) fn finding(sev: &str, file: &str) -> Value {
    json!({"severity": sev, "title": format!("{sev} in {file}"), "file": file, "line": 1, "why": "w",
        "fix": "f", "blastRadius": "", "source": "", "ruleId": "", "whereChecked": "", "harmLevel": "outage", "harm": "h"})
}

/// Every pending task of `step` answered with no finding.
pub(super) fn clean(run: &Path, step: &Value) {
    for id in ids(step) {
        answer(run, &id, &found(&[]));
    }
}

pub(super) fn next(run: &Path, w: &dyn Writer, said: &Said<'_>) -> Value {
    submit(run, None, said, w).unwrap()
}
