#![expect(
    clippy::unwrap_used,
    reason = "fixture failures must fail the owning test"
)]
//! A scratch repository, an isolated HOME and run store, and a controlled host CLI (`host.mjs`)
//! that answers each audit task by its kind as `MODE` says: `ok` finds nothing, `medium` finds one
//! Medium finding its verifier confirms, `unjudged` finds it and its verifier dies, `limit` says
//! the account's usage limit, `provider-error` says Codex's own error line for a provider's 500,
//! `hang` waits for a signal.
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use super::host::HOST;
pub use super::output::{read, result, stdout};
use super::stream::no_event;

pub struct Bench(tempfile::TempDir);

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
        let mut c = self.command_at(Path::new(env!("CARGO_BIN_EXE_craft")), backend, mode);
        c.arg("--no-preflight");
        Self::rooted(c)
    }

    /// [`Self::command`] with each model tried before its first task, as a run is by default.
    pub fn preflighted(&self, backend: &str, mode: &str) -> Command {
        Self::rooted(self.command_at(Path::new(env!("CARGO_BIN_EXE_craft")), backend, mode))
    }

    fn rooted(mut c: Command) -> Command {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../..")
            .canonicalize()
            .unwrap();
        c.arg("--craft-root").arg(root);
        c
    }

    /// The environment of every run by the executable `exe`: no plugin root named.
    pub fn env(&self, c: &mut Command, mode: &str) {
        c.env("HOME", self.path("home"))
            .env("USERPROFILE", self.path("home"))
            .env("FIXTURE", self.0.path())
            .env("RUN_DIR", self.path("run"))
            .env("MODE", mode)
            // No code graph is asked unless a test puts one in place.
            .env("CRAFT_CODE_GRAPH", "")
            .env_remove("CRAFT_RUNS_DIR")
            .env_remove("CRAFT_ROOT")
            .env_remove("CLAUDE_CONFIG_DIR")
            .env_remove("CRAFT_MEMORY")
            .current_dir(self.path("caller"));
    }

    /// `craft audit run` by the executable `exe`, naming no plugin root.
    pub fn command_at(&self, exe: &Path, backend: &str, mode: &str) -> Command {
        let mut c = Command::new(exe);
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
        .arg(self.path("host"));
        self.env(&mut c, mode);
        c
    }

    /// `craft audit run` over this bench's repository, a new run.
    pub fn new_run(&self, backend: &str, mode: &str) -> Command {
        let mut c = self.command(backend, mode);
        c.arg("--cwd")
            .arg(self.path("repo"))
            .arg("--run-dir")
            .arg(self.path("run"));
        c
    }

    pub fn start_with(&self, backend: &str, mode: &str, extra: &[&str]) -> Output {
        self.new_run(backend, mode).args(extra).output().unwrap()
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

    /// The run ended with `code`, and nothing of the event stream reached its stdout: the answer's
    /// alone (realm @nick/craft, node #690).
    pub fn expect(&self, out: &Output, code: i32) {
        assert_eq!(
            out.status.code(),
            Some(code),
            "fixture={}\nstdout={}\nstderr={}",
            self.0.path().display(),
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        no_event("stdout", &String::from_utf8_lossy(&out.stdout));
    }

    /// The resume hint the answer gives for the bench's run on `backend`, with the flags the bench
    /// gives that a resume reads from its arguments alone (realm @nick/craft, node #855).
    pub fn hint(&self, backend: &str) -> String {
        format!(
            "`craft audit run --backend {backend} --run '{}' --host-bin '{}' --concurrency '1' --no-preflight`",
            self.path("run").display(),
            self.path("host").display()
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
