#![expect(
    clippy::unwrap_used,
    reason = "fixture failures must fail the owning test"
)]
//! A scratch repository, an isolated HOME and run store, and a controlled host CLI (`host.mjs`)
//! that answers each audit task by its kind as `MODE` says: `ok` finds nothing, `medium` finds one
//! Medium finding its verifier confirms, `unjudged` finds it and its verifier dies, `limit` says
//! the account's usage limit, `hang` waits for a signal.
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use super::host::HOST;

pub struct Bench(tempfile::TempDir);

pub fn read(path: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
}

impl Bench {
    pub fn new() -> Self {
        let b = Self(tempfile::tempdir().unwrap());
        for dir in ["home", "repo", "caller"] {
            std::fs::create_dir_all(b.path(dir)).unwrap();
        }
        git(&b.path("repo"), &["init", "-q"]);
        std::fs::write(b.path("repo/tool.py"), "x = 1\n").unwrap();
        git(&b.path("repo"), &["add", "-A"]);
        std::fs::write(b.path("host.mjs"), HOST).unwrap();
        crate::common::write_executable(
            &b.path("host"),
            "#!/bin/sh\nexec node \"$FIXTURE/host.mjs\" \"$@\"\n",
        )
        .unwrap();
        b
    }

    pub fn path(&self, p: &str) -> PathBuf {
        self.0.path().join(p)
    }

    pub fn command(&self, backend: &str, mode: &str) -> Command {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../..")
            .canonicalize()
            .unwrap();
        let mut c = Command::new(env!("CARGO_BIN_EXE_craft"));
        c.args([
            "audit",
            "run",
            "--backend",
            backend,
            "--events",
            "json",
            "--concurrency",
            "1",
        ])
        .arg("--host-bin")
        .arg(self.path("host"))
        .arg("--craft-root")
        .arg(root)
        .env("HOME", self.path("home"))
        .env("USERPROFILE", self.path("home"))
        .env("FIXTURE", self.0.path())
        .env("RUN_DIR", self.path("run"))
        .env("MODE", mode)
        .env_remove("CRAFT_RUNS_DIR")
        .env_remove("CRAFT_ROOT")
        .current_dir(self.path("caller"));
        c
    }

    pub fn start_with(&self, backend: &str, mode: &str, extra: &[&str]) -> Output {
        self.command(backend, mode)
            .arg("--cwd")
            .arg(self.path("repo"))
            .arg("--run-dir")
            .arg(self.path("run"))
            .args(extra)
            .output()
            .unwrap()
    }

    pub fn start(&self, backend: &str, mode: &str) -> Output {
        self.start_with(backend, mode, &[])
    }

    pub fn resume(&self, backend: &str, mode: &str) -> Output {
        self.command(backend, mode)
            .arg("--run")
            .arg(self.path("run"))
            .output()
            .unwrap()
    }

    pub fn expect(&self, out: &Output, code: i32) {
        assert_eq!(
            out.status.code(),
            Some(code),
            "fixture={}\nstdout={}\nstderr={}",
            self.0.path().display(),
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }

    /// The resume hint the answer gives for the bench's run on `backend`.
    pub fn hint(&self, backend: &str) -> String {
        format!(
            "`craft audit run --backend {backend} --run '{}'`",
            self.path("run").display()
        )
    }

    pub fn calls(&self) -> Vec<Value> {
        std::fs::read_to_string(self.path("calls"))
            .unwrap_or_default()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    pub fn index(&self) -> Vec<String> {
        std::fs::read_to_string(self.path("home/.craft/runs/index.jsonl"))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }
}

/// The last event: `audit_result`.
pub fn result(out: &Output) -> Value {
    String::from_utf8_lossy(&out.stderr)
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .rfind(|v| v["type"] == "audit_result")
        .unwrap()
}

pub fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}
