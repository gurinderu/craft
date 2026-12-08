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
    /// Where the checkout's copy is made: `.craft/scratch/mutants` under the user's home when none
    /// ([`super::scratch`]).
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
/// The worker's copy's path, written before the copy is made; a line after it says why its
/// removal failed.
pub(crate) const COPY: &str = "copy";
/// What the report says of the copies the sweep left as they stand.
pub(crate) const NOTES: &str = "notes";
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
    #[cfg(test)]
    COPY_AT_RESULT.set(copy.as_ref().map(|c| c.0.exists()));
    // The copy goes once the result is written: removing it takes no part of a stop's grace.
    if let Some(mut copy) = copy
        && let Err(e) = copy.remove()
    {
        // The join names a copy still standing, with this.
        drop(append(&dir.join(COPY), &format!("\n{e}")));
    }
    written
}

#[cfg(test)]
thread_local! {
    /// Whether the copy stood when the result was written: none when there was none.
    pub(super) static COPY_AT_RESULT: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

fn append(path: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    std::fs::OpenOptions::new()
        .append(true)
        .open(path)?
        .write_all(text.as_bytes())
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
/// removed when it is dropped — as it unwinds too ([`super::scratch`]). The copy's path is written
/// to [`COPY`] before the copy is made, and the copies the sweep left to [`NOTES`], so the report
/// can name every copy that stays, a crash between included; a note that cannot be written ends
/// the run here.
pub(super) fn run(dir: &Path, req: &Request, start: Instant) -> (Came, Option<Scratch>) {
    let broken = |message: String| (Came::Broken { message }, None);
    for stale in [COPY, NOTES] {
        drop(std::fs::remove_file(dir.join(stale)));
    }
    if let Err(message) = write_diff(req, &dir.join(DIFF)) {
        return broken(message);
    }
    let scratch = match made(dir, req) {
        Ok(s) => s,
        Err(message) => return broken(message),
    };
    let tree = scratch.0.join(TREE);
    let copied = super::tree::copy(&req.top, &tree)
        .map_err(|e| format!("the checkout could not be copied for them: {e}"))
        .and_then(|()| {
            super::tree::as_repo(&tree)
                .map_err(|e| format!("the checkout's copy could not be made a git repository: {e}"))
        });
    let copied = copied.and_then(|()| {
        super::tree::carry_toolchain(&req.top, &req.workspace, &scratch.0)
            .map_err(|e| format!("the checkout's toolchain file could not be carried over: {e}"))
    });
    let came = match copied {
        Ok(()) => mutate(dir, req, &tree, start),
        Err(message) => Came::Broken { message },
    };
    (came, Some(scratch))
}

/// The copy's private directory, made once its way is checked, the copies a sweep left noted to
/// [`NOTES`] and its path recorded to [`COPY`]; `Err` why it was not made.
fn made(dir: &Path, req: &Request) -> Result<Scratch, String> {
    let root = place(req.scratch.as_deref(), craft_store::read::home())?;
    super::scratch::ready(&root).map_err(|e| {
        // Nothing is swept where others may write, but what is left there is named.
        let left = super::scratch::copies_in(&root);
        let left = if left > 0 {
            format!("; {left} copies of a checkout under it are not swept until it is closed")
        } else {
            String::new()
        };
        format!("the copy's directory cannot be used: {e}{left}")
    })?;
    let notes = super::scratch::sweep(&root).notes(&root);
    if !notes.is_empty() {
        std::fs::write(dir.join(NOTES), notes.join("; "))
            .map_err(|e| format!("the note of the copies left could not be written: {e}"))?;
    }
    super::scratch::make(&root, |at| record(&dir.join(COPY), at)).map_err(|e| {
        format!("the copy's private directory could not be made, or its place recorded: {e}")
    })
}

/// Where the copy goes: the request's own place, or `.craft/scratch/mutants` under the user's
/// `home`.
pub(super) fn place(scratch: Option<&Path>, home: Option<PathBuf>) -> Result<PathBuf, String> {
    match (scratch, home) {
        (Some(root), _) => Ok(root.to_owned()),
        (None, Some(home)) => Ok(super::scratch::home_root(&home)),
        (None, None) => Err("no home directory to make the checkout's copy in".into()),
    }
}

/// Writes `copy`'s path to `to`, as its bytes are.
fn record(to: &Path, copy: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    let bytes = std::os::unix::ffi::OsStrExt::as_bytes(copy.as_os_str()).to_vec();
    #[cfg(not(unix))]
    let bytes = copy.display().to_string().into_bytes();
    std::fs::write(to, bytes)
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
    let (program, mut cmd) = cargo_mutants(req, dir, tree);
    let logs = (
        File::create(dir.join("cargo-mutants.out")),
        File::create(dir.join("cargo-mutants.err")),
    );
    let (Ok(o), Ok(e)) = logs else {
        return Came::Broken {
            message: "its log files could not be created".into(),
        };
    };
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

/// The command that runs cargo-mutants over the copy at `tree`, and the program it starts (realm
/// @nick/craft, node #653). Started from the copy's private directory, beside the copy, with every
/// path it needs absolute: the reviewed checkout's own cargo config (an `[alias] mutants`) cannot
/// redirect it, as it would from the checkout. In the dev shell of the checkout's flake, named by
/// its absolute path, when the gate's cargo ran in it. None of the variables that locate a
/// repository, which a hook git runs sets to the checkout's own, reaches it, nor so the tests it
/// runs in the copy.
pub(super) fn cargo_mutants(req: &Request, dir: &Path, tree: &Path) -> (String, Command) {
    // Absolute: it starts elsewhere than where a relative run directory was named from.
    let whole = |p: PathBuf| std::path::absolute(&p).unwrap_or(p).display().to_string();
    let (diff, out, ws) = (
        whole(dir.join(DIFF)),
        whole(dir.to_owned()),
        whole(tree.join(&req.workspace)),
    );
    let top = whole(req.top.clone());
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
        (
            &req.nix,
            super::super::devshell::inside_of(&top, &req.cargo, &args),
        )
    } else {
        (&req.cargo, args.to_vec())
    };
    let beside = tree.parent().unwrap_or(tree);
    let mut cmd = Command::new(program);
    // Its builds in the copy's own directory, removed with it: a target directory the caller's
    // environment or cargo config names — the checkout's own among them — is not written over
    // with mutated builds.
    cmd.args(&all)
        .current_dir(beside)
        .env("CARGO_TERM_COLOR", "never")
        .env("CARGO_TARGET_DIR", whole(beside.join("target")));
    for var in crate::sources::REPO_VARS {
        cmd.env_remove(var);
    }
    (program.to_owned(), cmd)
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
