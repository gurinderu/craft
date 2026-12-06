//! The process that runs cargo-mutants for a review (realm @nick/craft, node #648): started by
//! `review start` and left to run beside the lens rounds in a session of its own, so the step
//! that started it ends without it. cargo-mutants runs in a session of its own too, so one stop of
//! its group reaches every test it runs; the worker stops it past its budget, or once the join
//! asks by writing `stop` — only the worker signals it, holding it as its child, so no process id
//! is signalled after another took it. cargo-mutants runs in the worker's own copy of the checkout
//! ([`super::tree`]), made in a directory of the user's own and removed once its result is written
//! ([`super::scratch`]). What it came to it writes last, as `result.json`, beside
//! cargo-mutants' own `mutants.out/`; a request it cannot read is a result too.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use super::MutantsError;
use super::scratch::Scratch;

/// How often the running cargo-mutants is checked for having exited or being asked to stop.
const POLL: Duration = Duration::from_millis(200);

/// What the worker is asked to do, as `review start` writes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Request {
    /// The checkout's top level: where git and the dev shell run, and what is copied for
    /// cargo-mutants to mutate.
    pub top: PathBuf,
    /// The cargo workspace, repository-relative ('' at the top): cargo-mutants reads the diff's
    /// paths from its root (node #624).
    pub workspace: String,
    /// What the review's change is against; the diff starts at its merge-base, as the review's.
    pub base: String,
    /// Whether cargo runs inside the flake's dev shell, as the gate's did.
    pub inside: bool,
    pub budget_secs: u64,
    /// The program cargo is: `cargo`, or a stand-in under test.
    pub cargo: String,
    /// The program nix is, for the dev shell: `nix`, or a stand-in under test.
    #[serde(default = "nix")]
    pub nix: String,
    /// Where the checkout's copy is made: the OS temp directory when none ([`super::scratch`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scratch: Option<PathBuf>,
}

fn nix() -> String {
    "nix".into()
}

/// What the worker came to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "ran")]
pub(crate) enum Came {
    /// cargo-mutants exited with `code` (2: some mutant survived; 0: none did).
    Exited { code: Option<i32> },
    /// cargo-mutants is not installed.
    Missing,
    /// Its budget ran out after `secs`.
    TimedOut { secs: u64 },
    /// The join asked it to stop.
    Stopped,
    /// cargo-mutants found no mutant in the change: it exits 0 and writes no `mutants.out/`
    /// ([`NO_MUTANTS`]).
    NoMutants,
    /// It could not be started, or the request or the diff not read.
    Broken { message: String },
}

pub(crate) const REQUEST: &str = "request.json";
pub(crate) const RESULT: &str = "result.json";
pub(crate) const STOP: &str = "stop";
pub(crate) const ERR: &str = "worker.err";
pub(crate) const DIFF: &str = "change.diff";
/// The checkout's copy, inside the worker's private directory ([`super::scratch`]).
const TREE: &str = "tree";
/// What the report says of a copy no later worker removes, when the worker made one.
pub(crate) const UNSWEPT: &str = "unswept";
/// What cargo-mutants 27.1.0 says on stderr, exiting 0 with no `mutants.out/`, when the diff
/// holds no mutant: no mutant in its lines, no Rust source in it (a manifest-only change), or no
/// line at all.
const NO_MUTANTS: [&str; 3] = [
    "No mutants to filter",
    "Diff changes no Rust source files",
    "Diff file is empty",
];

/// Runs the request in `dir` (the run's mutants directory) to its end and writes what it came to.
///
/// # Errors
/// When the result cannot be written.
pub fn work(dir: &Path) -> Result<(), MutantsError> {
    let start = Instant::now();
    let (came, copy) = match request(dir) {
        Ok(req) => run(dir, &req, start),
        Err(e) => (
            Came::Broken {
                message: e.to_string(),
            },
            None,
        ),
    };
    let written = write_result(dir, &came);
    // The copy goes once the result is written: removing it takes no part of a stop's grace.
    drop(copy);
    written
}

fn request(dir: &Path) -> Result<Request, MutantsError> {
    let path = dir.join(REQUEST);
    let text = std::fs::read_to_string(&path).map_err(|source| MutantsError::Io {
        what: format!("reading {}", path.display()),
        source,
    })?;
    serde_json::from_str(&text).map_err(|source| MutantsError::Json {
        what: format!("reading {}", path.display()),
        source,
    })
}

fn write_result(dir: &Path, came: &Came) -> Result<(), MutantsError> {
    let text = serde_json::to_string(came).map_err(|source| MutantsError::Json {
        what: "the result".into(),
        source,
    })?;
    let (tmp, to) = (dir.join(format!("{RESULT}.tmp")), dir.join(RESULT));
    let io = |source| MutantsError::Io {
        what: format!("writing {}", to.display()),
        source,
    };
    std::fs::write(&tmp, text).map_err(io)?;
    std::fs::rename(&tmp, &to).map_err(io)
}

/// Runs cargo-mutants in a copy of the checkout ([`super::tree`]; realm @nick/craft, node #653),
/// its budget counted from `start`, before the copy; what it came to, and the copy, which is
/// removed when it is dropped — as it unwinds too ([`super::scratch`]).
pub(super) fn run(dir: &Path, req: &Request, start: Instant) -> (Came, Option<Scratch>) {
    let broken = |message: String| (Came::Broken { message }, None);
    // A note an earlier worker in this directory left.
    drop(std::fs::remove_file(dir.join(UNSWEPT)));
    if let Err(message) = write_diff(req, &dir.join(DIFF)) {
        return broken(message);
    }
    let Some(root) = req.scratch.clone().or_else(super::scratch::root) else {
        return broken("no home directory to make the checkout's copy in".into());
    };
    super::scratch::sweep(&root);
    let scratch = match super::scratch::make(&root) {
        Ok(s) => s,
        Err(e) => {
            return broken(format!(
                "the copy's private directory could not be made: {e}"
            ));
        }
    };
    if scratch.unswept() {
        drop(std::fs::write(
            dir.join(UNSWEPT),
            super::scratch::unswept_note(&scratch.0),
        ));
    }
    let tree = scratch.0.join(TREE);
    let came = match super::tree::copy(&req.top, &tree) {
        Ok(()) => mutate(dir, req, &tree, start),
        Err(e) => Came::Broken {
            message: format!("the checkout could not be copied for them: {e}"),
        },
    };
    (came, Some(scratch))
}

#[cfg(test)]
thread_local! {
    /// Makes the worker panic once its copy is made: a test of what it leaves when it does.
    pub(super) static PANIC_AFTER_COPY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// cargo-mutants `--in-place` in `tree`, the run's own copy of the checkout: what it copies of a
/// workspace itself leaves out every file above it.
fn mutate(dir: &Path, req: &Request, tree: &Path, start: Instant) -> Came {
    #[cfg(test)]
    assert!(
        !PANIC_AFTER_COPY.with(std::cell::Cell::get),
        "the worker panics after its copy"
    );
    let diff = dir.join(DIFF);
    let ws = tree.join(&req.workspace);
    let (diff, out, ws) = (
        diff.display().to_string(),
        dir.display().to_string(),
        ws.display().to_string(),
    );
    let args = [
        "mutants",
        "--in-diff",
        &diff,
        "-o",
        &out,
        "-d",
        &ws,
        "--in-place",
        "--no-shuffle",
        "--colors",
        "never",
    ];
    let (program, all): (&str, Vec<&str>) = if req.inside {
        (&req.nix, super::super::devshell::inside(&req.cargo, &args))
    } else {
        (&req.cargo, args.to_vec())
    };
    let logs = (
        File::create(dir.join("cargo-mutants.out")),
        File::create(dir.join("cargo-mutants.err")),
    );
    let (Ok(o), Ok(e)) = logs else {
        return Came::Broken {
            message: "its log files could not be created".into(),
        };
    };
    let mut cmd = Command::new(program);
    cmd.args(&all)
        .current_dir(&req.top)
        .env("CARGO_TERM_COLOR", "never");
    cmd.stdin(Stdio::null()).stdout(o).stderr(e);
    crate::cancel::detached(&mut cmd);
    match cmd.spawn() {
        Ok(child) => watch(child, dir, start, Duration::from_secs(req.budget_secs)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Came::Missing,
        Err(e) => Came::Broken {
            message: format!("{program} could not start: {e}"),
        },
    }
}

/// Waits for cargo-mutants, stopping its group past `budget` from `start` or once `stop` appears
/// in `dir`.
fn watch(mut child: std::process::Child, dir: &Path, start: Instant, budget: Duration) -> Came {
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return exited(status.code(), dir),
            Ok(None) if dir.join(STOP).exists() => {
                crate::cancel::kill_group(&mut child);
                return Came::Stopped;
            }
            Ok(None) if start.elapsed() >= budget => {
                crate::cancel::kill_group(&mut child);
                return Came::TimedOut {
                    secs: start.elapsed().as_secs(),
                };
            }
            Ok(None) => std::thread::sleep(POLL),
            Err(e) => {
                return Came::Broken {
                    message: e.to_string(),
                };
            }
        }
    }
}

/// cargo-mutants' exit, or cargo's own when no `mutants` subcommand is installed: it then exits
/// with an error and writes no `mutants.out/`.
fn exited(code: Option<i32>, dir: &Path) -> Came {
    if dir.join("mutants.out").join("outcomes.json").is_file() {
        return Came::Exited { code };
    }
    let err = std::fs::read_to_string(dir.join("cargo-mutants.err")).unwrap_or_default();
    if err.contains("no such command") {
        return Came::Missing;
    }
    if code == Some(0) && NO_MUTANTS.iter().any(|said| err.contains(said)) {
        return Came::NoMutants;
    }
    let last = super::super::check::last_line(&err);
    Came::Broken {
        message: format!("cargo-mutants wrote no outcomes (exit {code:?}): {last}"),
    }
}

/// The change from its merge-base with `base`, its paths from the workspace's root, written to
/// `to`: what the review's own diff holds, printed whatever the user's git config says.
fn write_diff(req: &Request, to: &Path) -> Result<(), String> {
    let diff = crate::git::relative_diff(&req.top, &req.base, &req.workspace)
        .map_err(|e| format!("the change's diff could not be read: {e}"))?;
    std::fs::write(to, diff).map_err(|e| format!("the diff could not be written: {e}"))
}
