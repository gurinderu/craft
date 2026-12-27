//! An audit run opened: its arguments refused or kept, its project scouted, its mechanical gate
//! run and its dimensions' code graph read beside it, the lens agents and dimensions of its first
//! pass handed out unless that gate was red.

use std::path::{Component, Path, PathBuf};

use craft_review::filing::Writer;
use craft_review::gate::{Gate, GateSetup};
use craft_step::Aside;
use serde_json::Value;

use crate::AuditError;
use crate::batch::Tracked;
use crate::scout;
use crate::state::{self, Args, AuditState, Phase, STATE_VERSION};

use super::{advance, filing, step};

/// What an audit run is opened with.
#[derive(Debug, Clone)]
pub struct StartOptions {
    /// A directory inside the repository to audit.
    pub cwd: PathBuf,
    pub run_dir: PathBuf,
    pub args: Args,
    /// How its mechanical gate is run; `None`, none runs (`--no-gate`).
    pub gate: Option<GateSetup>,
    /// How its dimensions read the code graph; `None`, none runs (`--no-dimensions`).
    pub dimensions: Option<crate::dimensions::DimensionSetup>,
}

/// Why `path` cannot name a part of the project, `None` when it can: a path from the repository
/// root, without `.` or `..`.
fn bad_path(path: &str) -> Option<&'static str> {
    if path.trim().is_empty() {
        return Some("it is blank");
    }
    if path.chars().any(char::is_control) {
        return Some("it holds a control character");
    }
    let parts: Vec<Component<'_>> = Path::new(path).components().collect();
    if parts
        .iter()
        .any(|c| matches!(c, Component::Prefix(_) | Component::RootDir))
    {
        return Some("it must be a path from the repository root, not an absolute one");
    }
    let dots = parts
        .iter()
        .any(|c| matches!(c, Component::CurDir | Component::ParentDir));
    dots.then_some("it must not hold `.` or `..`: leave --path out to audit the whole project")
}

/// Refuses what no audit can run with, before any agent.
fn refuse(args: &Args) -> Result<(), AuditError> {
    if args.batch_bytes == 0 {
        return Err(AuditError::Refused(
            "the batch budget must be at least one byte".into(),
        ));
    }
    if args.lens_agents == Some(0) {
        return Err(AuditError::Refused(
            "the lens-agent budget must buy at least one agent".into(),
        ));
    }
    for p in &args.paths {
        if let Some(why) = bad_path(p) {
            return Err(AuditError::Refused(format!(
                "the path {p:?} is refused: {why}"
            )));
        }
    }
    Ok(())
}

/// Refuses a path under which the repository tracks no file: a misspelt path would read as a
/// clean audit of nothing.
fn every_path_holds_files(args: &Args, files: &[Tracked]) -> Result<(), AuditError> {
    for p in &args.paths {
        let p = p.trim_end_matches('/');
        if !files.iter().any(|f| crate::scope::under(p, &f.path)) {
            return Err(AuditError::Refused(format!(
                "the path {p:?} holds no file git tracks in the working tree"
            )));
        }
    }
    Ok(())
}

/// Checks a new run before its host is asked anything — a path it names must hold a tracked file
/// — and returns the repository's root.
///
/// # Errors
/// When the arguments, the repository or the run directory are refused.
pub fn check_start(opts: &StartOptions) -> Result<PathBuf, AuditError> {
    let root = opened(opts)?;
    // A whole-project audit names no path to check: its one listing is the scout's, at the start.
    if !opts.args.paths.is_empty() {
        every_path_holds_files(&opts.args, &scout::tracked(&root, &opts.args.paths)?)?;
    }
    Ok(root)
}

/// The repository's root, the run's arguments, repository and directory refused first.
fn opened(opts: &StartOptions) -> Result<PathBuf, AuditError> {
    refuse(&opts.args)?;
    let cwd = opts
        .cwd
        .canonicalize()
        .map_err(|source| AuditError::NoRepo {
            path: opts.cwd.clone(),
            source,
        })?;
    let root = craft_review::git::toplevel(&cwd).map_err(|e| AuditError::NotGit {
        path: cwd.clone(),
        why: craft_step::left::chain(&e),
    })?;
    let dir = &opts.run_dir;
    // A directory a run filed from is not a new run's: its kept filing would answer for this one,
    // and the degraded notes a host kept there would be read as this run's.
    if state::state_path(dir).exists()
        || filing::filing_path(dir).exists()
        || craft_step::noted::left(dir).is_some()
    {
        return Err(AuditError::RunExists(dir.clone()));
    }
    Ok(root)
}

/// `args` with the identity its passes' records file under, made for this start when it records.
fn identified(args: &crate::state::Args, dir: &std::path::Path) -> crate::state::Args {
    let mut args = args.clone();
    if let Some(r) = args.record.as_mut().filter(|r| r.id.is_empty()) {
        r.id = craft_store::identity::new_run_id(dir);
    }
    args
}

/// Opens a run in `opts.run_dir`, runs its gate and hands out its first lens agents — none over a
/// red gate, which ends the run at once; `w` files its record when it records and a pass ends.
///
/// # Errors
/// When the run is refused, the project cannot be listed, or a file cannot be written.
pub fn start(opts: &StartOptions, w: &dyn Writer) -> Result<Value, AuditError> {
    start_watched(opts, w, &|| {})
}

/// [`start`], calling `taken` once the run can no longer be refused on what it was asked, as its
/// long part begins: the gate and the dimensions' code graph.
///
/// # Errors
/// As [`start`].
pub fn start_watched(
    opts: &StartOptions,
    w: &dyn Writer,
    taken: &dyn Fn(),
) -> Result<Value, AuditError> {
    let root = opened(opts)?;
    // The one listing both the paths' check and the scout read.
    let files = scout::tracked(&root, &opts.args.paths)?;
    every_path_holds_files(&opts.args, &files)?;
    let profiles = scout::profiles()?;
    let dir = &opts.run_dir;
    craft_store::home_dir::create_dir_all(dir).map_err(|source| AuditError::NoDir {
        path: dir.clone(),
        source,
    })?;
    let scouted = scout::scout(&files, &profiles, opts.args.batch_bytes);
    let mut s = AuditState {
        version: STATE_VERSION,
        scout: scouted.clone(),
        cwd: root,
        args: identified(&opts.args, dir),
        gate: Gate::default(),
        seeds: Vec::new(),
        gate_cut: false,
        dimensions: None,
        memory: None,
        phase: Phase::Lens,
        pass: 1,
        tasks: Vec::new(),
        degraded: Vec::new(),
        notes: Vec::new(),
        stopped: None,
        recovered_stop: None,
    };
    taken();
    // The dimensions' graph is read beside the gate, as a review reads its consumers list.
    let root = s.cwd.clone();
    let dimensions =
        crate::dimensions::graph::beside(&root, &scouted, opts.dimensions.as_ref(), || {
            super::gate::gate(&mut s, opts.gate.as_ref(), dir);
        });
    s.dimensions = Some(dimensions);
    // A stop during the gate leaves no gate a lens could stand on: the run ends here, kept.
    if s.gate_cut {
        state::save(dir, &s)?;
        return Err(AuditError::GateCut(dir.clone()));
    }
    // A red gate blocks before any lens, as the review's does; an unknown installation hands
    // out no agent, not even the recall's.
    if s.gate.exit().is_none() && crate::prompts::root::unrooted(&mut s) {
        return step(dir, &mut s, Aside::default(), None, w);
    }
    crate::memory::open(&mut s)?;
    if s.gate.exit().is_none() {
        advance::open_pass(&mut s, &profiles)?;
    }
    step(dir, &mut s, Aside::default(), None, w)
}

#[cfg(test)]
mod tests;
