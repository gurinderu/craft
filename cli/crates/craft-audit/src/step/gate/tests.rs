//! The gate an audit's start runs, its tools stand-ins on a PATH of their own: red, it blocks the
//! audit before any lens ([`red`]); unknown, it holds an Approve at Warning, and turned off it is
//! named ([`held`]); its seeds reach the lenses and the verifiers ([`seeds`]); scoped to one
//! package, it lints that one, and a stop during it ends the start ([`scope`]).

use std::path::Path;
use std::time::Duration;

use craft_review::gate::GateSetup;
use serde_json::Value;

use crate::step::tests::{Fake, Scratch, args};
use crate::step::{StartOptions, record_path, start};

mod held;
mod red;
mod scope;
mod seeds;

#[path = "../../../../../test-support/exe.rs"]
mod exe;

pub(super) fn tool(dir: &Path, name: &str, script: &str) {
    exe::write_executable(&dir.join(name), &format!("#!/bin/sh\n{script}\n")).unwrap();
}

pub(super) fn setup(tools: &Path) -> GateSetup {
    GateSetup {
        budget: Duration::from_secs(30),
        path: Some(tools.as_os_str().to_owned()),
        ..GateSetup::default()
    }
}

pub(super) fn open(s: &Scratch, tools: &Path) -> Value {
    let opts = StartOptions {
        dimensions: None,
        cwd: s.repo.clone(),
        run_dir: s.run.clone(),
        args: args(None),
        gate: Some(setup(tools)),
    };
    start(&opts, &Fake::default()).unwrap()
}

pub(super) fn read(p: &Path) -> String {
    std::fs::read_to_string(p).unwrap()
}

pub(super) fn record(s: &Scratch) -> Value {
    serde_json::from_str(&read(&record_path(&s.run))).unwrap()
}

/// `nix` as `flake` says, each call logged to `nix.log`, statix as `statix` says and deadnix clean.
pub(super) fn nix(tools: &Path, flake: &str, statix: &str) {
    let log = tools.join("nix.log");
    tool(
        tools,
        "nix",
        &format!("echo \"$*\" >> '{}'\n{flake}", log.display()),
    );
    tool(tools, "statix", statix);
    tool(tools, "deadnix", "exit 0");
}

pub(super) const NIX: [&str; 3] = ["flake.nix", "a.nix", "tool.py"];

/// semgrep with the repository's own rules finding one WARNING in `src/a.rs`: a Medium seed.
pub(super) fn semgrep(tools: &Path) {
    tool(
        tools,
        "semgrep",
        r#"printf '%s' '{"results":[{"check_id":"no-unwrap","path":"src/a.rs","start":{"line":1},"extra":{"severity":"WARNING","message":"unwrap in library code"}}],"errors":[],"paths":{"scanned":["src/a.rs"]}}'"#,
    );
}
