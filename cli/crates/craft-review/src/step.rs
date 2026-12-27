//! The step protocol (realm @nick/craft, node #453): the CLI decides what work a review needs and
//! starts no agent; the host runs the tasks each step hands out and submits their answers, and the
//! next step reads them. `start` opens a run, `submit` advances it, [`crate::status`] reads it.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::Error;
use crate::coverage;
use crate::extra;
use crate::finished;
use crate::gate;
use crate::handoff;
use crate::memory::Memory;
use crate::phases::{hold_covers, settle_memory};
use crate::profile::Profile;
use crate::prompts::{PromptContext, ReScope, SPEC_MAX};
use crate::publish::{self, PostSetup, Publish};
use crate::rereview;
use crate::rounds::Rounds;
use crate::state::{self, Phase, RunState, STATE_VERSION, Track};
use crate::stop;
use crate::units;

mod allowed;
mod answers;
mod open;
mod options;
mod prepare;

use answers::move_on;
use craft_step::{Aside, Hold};
use craft_step::{noted, take};
use open::{open_dir, pr_worktree, read_change, refuse_delta_over_branch};
pub use options::StartOptions;
use prepare::{choose_extra, choose_units, prepare, scouts};

/// Why a run could not be opened or moved on, beyond its parts' own errors.
#[derive(Debug, thiserror::Error)]
pub enum StepError {
    #[error("reading the repository {}", path.display())]
    NoRepo {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("{} holds a run already", .0.display())]
    RunExists(PathBuf),
    #[error("{} holds files of another run: resume that run, or start this one in another directory", .0.display())]
    Leftovers(PathBuf),
    #[error("creating {}", path.display())]
    NoDir {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("the run in {} is done", .0.display())]
    Done(PathBuf),
    #[error("answer for {0}, which is no pending task of this run")]
    UnknownTask(String),
    #[error("HEAD moved since this run stopped ({old} → {new}); start a new review")]
    Moved { old: String, new: String },
    #[error(
        "tracked files changed since this run stopped (HEAD {0} unchanged); start a new review"
    )]
    Changed(String),
    #[error("the run has no plan")]
    NoPlan,
    #[error("writing {}", path.display())]
    NoReport {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error(transparent)]
    Scope(#[from] crate::scope::ScopeError),
    /// The pull request given (`pr`) has a head `HEAD` does not hold: the refusal, saying how to
    /// review its head ([`rereview::branch::resolve`]).
    #[error("{0}")]
    PrHead(String),
    /// An argument the review refuses before any work (e.g. a malformed CLI `--prior-decisions`
    /// file), exiting as a refused argument does.
    #[error("{0}")]
    Refused(String),
    /// `--delta` over a base at or before where the branch leaves origin's default branch:
    /// the round would review the whole branch with no earlier review behind it, yet never approve
    /// (realm @nick/craft, node #523). `uncarried` says why the branch's chain was not carried over
    /// a rewrite or past a restart marker, when it was not: the base given may be the reviewed commit
    /// already (node #1059).
    #[error(
        "--delta reviews only the fix commits since an earlier review, but the base {base} reaches \
         back to {point}, where this branch leaves {trunk}: the round would review the whole branch \
         with no earlier review behind it, and its verdict could never be Approve. Give --base the \
         commit an earlier review reviewed, or drop --delta for a full review{}",
        not_carried(.uncarried.as_deref())
    )]
    DeltaOverBranch {
        base: String,
        point: String,
        trunk: String,
        uncarried: Option<String>,
    },
}

/// What a refused delta adds of the `why` its branch's chain was not carried over.
fn not_carried(why: Option<&str>) -> String {
    why.map_or_default(|why| {
        format!("; the chain of the branch's earlier rounds was not carried over: {why}")
    })
}

/// Opens a run in `opts.run_dir` and hands out its first tasks.
///
/// # Errors
/// When the repository or base cannot be read, the run directory holds a run already or a
/// non-empty `tasks/` or `answers/`, the pull request given (`pr`) has a head `HEAD` does not hold
/// ([`StepError::PrHead`]), or the state cannot be written.
pub fn start(opts: &StartOptions) -> Result<Value, Error> {
    start_watched(opts, &|| {})
}

/// [`start`], calling `taken` once the run can no longer be refused on what it was asked, as its
/// long part begins: the sources, the gate and the consumers list. Never called for a run that ends
/// before them.
///
/// # Errors
/// As [`start`].
pub fn start_watched(opts: &StartOptions, taken: &dyn Fn()) -> Result<Value, Error> {
    let cwd = repo_of(opts)?;
    let dir = &opts.run_dir;
    open_dir(dir)?;
    let (cwd, laid) = pr_worktree(cwd, dir, opts)?;
    let (scope, branch_diff) = read_change(&cwd, opts)?;
    let profiles = Profile::all()?;
    let runs = opts.runs_or_parent();
    let (mut chain, pr_note) = rereview::begin(
        &cwd,
        runs.as_deref().unwrap_or(dir),
        opts.asked(),
        opts.full_every,
        &branch_diff.base,
        scope.as_deref(),
        opts.chain_lookup(dir),
    )?;
    chain.worktree = laid.map(|l| l.line);
    keep_ask(&mut chain, &cwd, opts, &profiles);
    let pr_note = chain.worktree.clone().into_iter().chain(pr_note);
    let resolved = resolve_scope(&cwd, &mut chain, branch_diff, opts)?;
    let (diff, re_review) = (resolved.diff, resolved.re_review);
    let shadow = crate::read::shadow::of_chain(&mut chain, &diff, re_review);
    refuse_delta_over_branch(&cwd, opts.delta, re_review, &diff, &chain)?;
    let diff = open::across(&cwd, (opts.delta, re_review), diff, scope.as_deref())?;
    let (spec, recall_paths, recall_base) = resolved.recall.finalize(&diff);
    let (tracks, uncovered, runbooks) = tracks_of(&cwd, &diff, &profiles);
    let context = build_context(
        &cwd,
        (&diff, &tracks, &profiles),
        (spec, re_review, scope),
        opts,
    );
    let capped = capped_of(&diff, &tracks, runbooks.unread);
    let fell_back = open::across_note(&diff);
    let (optional, unknown) = crate::optional::request(opts.optional.as_deref(), &profiles);
    let notes =
        crate::optional::unknown_note(opts.optional.as_deref().unwrap_or(""), &unknown, &profiles);
    let degraded = runbooks
        .notes
        .into_iter()
        .chain(fell_back)
        .chain(resolved.note)
        .collect();
    // The period's whole-diff re-read runs light whatever depth was asked, decided here once the
    // scope is known (realm @nick/craft, node #1057).
    let lowered = chain.lowers_depth(re_review);
    chain.lightened = lowered && !opts.light;
    let light = opts.light || lowered;
    let mut run = RunState {
        version: STATE_VERSION,
        tasks: Vec::new(),
        context,
        diff,
        tracks,
        uncovered,
        light,
        delta: opts.delta && re_review != ReScope::Rescan,
        optional,
        phase: Phase::Scout,
        rounds: Rounds::with_budget(opts.lens_agents),
        findings: Vec::new(),
        settled: Vec::new(),
        folded_keys: std::collections::BTreeMap::new(),
        notes: notes.into_iter().chain(pr_note).collect(),
        not_run: Vec::new(),
        capped,
        degraded,
        skills_unresolved: Vec::new(),
        verdict: None,
        exit: None,
        chain,
        memory: opts.memory(),
        gate: gate::Gate::default(),
        critic: crate::critic::Critic::default(),
        extra: extra::Extra::default(),
        units: units::Units::default(),
        watch: stop::Watch::default(),
        stopped: None,
        publish: Publish::asked(opts.comment),
        telemetry: crate::telemetry::Tally::default(),
        // Its host binary as its tasks find it where they start, craft's own worktree of a pull
        // request included, in the state's first save (realm @nick/craft, node #856).
        driven: opts.driven.clone().map(|d| d.rooted(&cwd)),
        recovered_stop: None,
        aside: String::new(),
        read: crate::read::Reads::new(shadow),
    };
    run.exit = coverage_exit(
        &run,
        &profiles,
        opts.base.is_some() || re_review != ReScope::First,
    );
    // The prior round's open findings are adjudicated beside the scouts, neither waiting on the
    // other; those the fixes may not have touched are asked about first.
    let adjudicators = rereview::first_tasks(&run.context, &run.chain, &run.diff, &profiles)?;
    prepare_or_end(&cwd, (dir, &profiles), (opts, taken), &mut run);
    choose_units(&cwd, opts.unit_scope, &mut run, &profiles);
    choose_extra(&cwd, opts, &mut run);
    scouts_and_recall(
        &mut run,
        &profiles,
        opts.recall,
        (&recall_paths, &recall_base),
    )?;
    run.tasks.extend(adjudicators);
    first_step(dir, &mut run)
}

/// Keeps in `chain` what the run is asked and the tree in `cwd` it starts beside, which decide
/// whether an earlier round answers it (realm @nick/craft, node #1054).
fn keep_ask(chain: &mut rereview::Chain, cwd: &Path, opts: &StartOptions, profiles: &[Profile]) {
    chain.depth = Some(opts.depth(cwd, profiles));
    chain.given = crate::chain::cover::given(&opts.memory());
    chain.untracked = crate::git::untracked(cwd).unwrap_or_default();
    chain.gate_from.clone_from(&opts.gate_from);
}

/// Builds the [`PromptContext`] for a new run.
fn build_context(
    cwd: &Path,
    (diff, tracks, profiles): (&crate::git::Diff, &[Track], &[Profile]),
    (spec, re_review, scope): (String, ReScope, Option<String>),
    opts: &StartOptions,
) -> PromptContext {
    let repo = cwd.display().to_string();
    PromptContext {
        prose: prose_of(tracks, profiles),
        top: top_below(cwd, &repo),
        repo,
        base: diff.base.clone(),
        spec,
        craft_root: opts.craft_root.clone(),
        craft_version: opts.craft_version.clone(),
        re_review,
        strict: opts.strict,
        graph_project: crate::complexity::project(&cwd.display().to_string()).unwrap_or_default(),
        scope,
        across: diff.across.clone(),
        ..PromptContext::default()
    }
}

/// How `spec` and memory recall inputs are derived once `open::across` has run: either kept from
/// the pre-scope whole-branch `branch_diff`, or derived from the final post-`open::across` `diff`.
enum RecallInputs {
    Kept {
        spec: String,
        paths: Vec<String>,
        base: String,
    },
    FromDiff,
}

impl RecallInputs {
    /// Returns `(spec, recall_paths, recall_base)`, deriving from `diff` after `open::across` has
    /// stripped any merged trunk commits whenever the review scope takes its inputs from `diff`.
    fn finalize(self, diff: &crate::git::Diff) -> (String, Vec<String>, String) {
        match self {
            Self::Kept { spec, paths, base } => (spec, paths, base),
            Self::FromDiff => (
                diff.log.chars().take(SPEC_MAX).collect(),
                diff.files.clone(),
                diff.base.clone(),
            ),
        }
    }
}

/// The resolved review scope, spec text / memory recall inputs, and any re-scan fallback note.
struct ResolvedScope {
    diff: crate::git::Diff,
    re_review: ReScope,
    note: Option<String>,
    recall: RecallInputs,
}

/// Whether `full` (a `refs/heads/*` or `refs/remotes/*` ref name) names the current branch itself
/// — either `HEAD`'s symbolic target, `refs/heads/<branch>`, or `refs/remotes/<remote>/<branch>`.
fn is_current_branch(cwd: &Path, full: &str, branch: Option<&str>) -> bool {
    if crate::git::symbolic_full_name(cwd, "HEAD").as_deref() == Some(full) {
        return true;
    }
    let Some(name) = branch else {
        return false;
    };
    if full.strip_prefix("refs/heads/") == Some(name) {
        return true;
    }
    full.strip_prefix("refs/remotes/")
        .and_then(|rest| rest.split_once('/'))
        .is_some_and(|(_, remote_branch)| remote_branch == name)
}

/// Whether `rev` names a branch ref other than the current branch (e.g. `origin/main`,
/// `origin/release`, `main`), meaning `--base <rev>` targets a whole branch rather than a narrow
/// delta commit.
fn is_other_branch_ref(cwd: &Path, rev: &str, branch: Option<&str>) -> bool {
    if rev == "HEAD" {
        return false;
    }
    let Some(full) = crate::git::symbolic_full_name(cwd, rev) else {
        return false;
    };
    let is_branch = full.starts_with("refs/heads/") || full.starts_with("refs/remotes/");
    is_branch && !is_current_branch(cwd, &full, branch)
}

/// Whether `merge_base` sits at or before where `HEAD` leaves origin's default branch.
fn at_or_before_trunk(cwd: &Path, merge_base: &str) -> bool {
    !merge_base.is_empty()
        && crate::git::trunk_point(cwd)
            .is_some_and(|(_, point)| crate::git::holds(cwd, &point, merge_base))
}

/// Resolves the review diff scope (`First`, `Fixes`, or `Rescan`), keeping `chain.base`, `spec`,
/// and memory recall paths aligned with the post-`open::across` reviewed diff on `First`,
/// `Rescan`, and narrow `--delta --base <commit>` `Fixes` rounds. Whole-branch `Fixes` rounds
/// (default base, non-`--delta`, or `--delta --base` pointing at a target branch / trunk) keep
/// their branch-wide `chain.base`, `spec`, and memory recall (except when `diff.merge_base` equals
/// a non-trunk `branch_base`, where taking `RecallInputs::FromDiff` strips merged trunk commits).
fn resolve_scope(
    cwd: &Path,
    chain: &mut rereview::Chain,
    branch_diff: crate::git::Diff,
    opts: &StartOptions,
) -> Result<ResolvedScope, Error> {
    let delta_base = opts.delta && opts.base.is_some();
    let on_trunk = at_or_before_trunk(cwd, &branch_diff.merge_base);
    // The commit a rebase set off the branch meets it where the old branch began, but the chain was
    // carried over to the commit that took its place (realm @nick/craft, node #1059).
    let carried = chain.prior.as_ref().is_some_and(|p| p.rebased.is_some());
    let narrow_delta = delta_base
        && (carried || !on_trunk)
        && !is_other_branch_ref(cwd, &branch_diff.base, chain.branch.as_deref());
    let branch_base = branch_diff.merge_base.clone();
    let kept = RecallInputs::Kept {
        spec: branch_diff.log.chars().take(SPEC_MAX).collect(),
        paths: branch_diff.files.clone(),
        base: branch_diff.base.clone(),
    };
    let (diff, re_review, note) =
        rereview::scope(cwd, chain, branch_diff, narrow_delta, &opts.cancel)?;
    let same_non_trunk_base = re_review == ReScope::Fixes
        && !on_trunk
        && !branch_base.is_empty()
        && diff.merge_base == branch_base;
    let from_diff = match re_review {
        ReScope::First | ReScope::Rescan => true,
        ReScope::Fixes => narrow_delta || same_non_trunk_base,
    };
    if re_review == ReScope::Fixes && narrow_delta {
        chain.base.clone_from(&diff.base);
    }
    let recall = if from_diff {
        RecallInputs::FromDiff
    } else {
        kept
    };
    Ok(ResolvedScope {
        diff,
        re_review,
        note,
        recall,
    })
}

/// The scouts of a run going on to its lenses — none for one that ends at once —, and the recall
/// of the project's memory for the branch's `paths` from `base` when asked (`recall`) and there
/// are any.
fn scouts_and_recall(
    run: &mut RunState,
    profiles: &[Profile],
    recall: bool,
    (paths, base): (&[String], &str),
) -> Result<(), Error> {
    if run.exit.is_some() {
        return Ok(());
    }
    run.tasks = scouts(run, profiles)?;
    if recall && !paths.is_empty() {
        let task = Memory::recall_task(&run.context.repo, paths, base)?;
        run.tasks.push(task);
    }
    Ok(())
}

/// What a run going on to its lenses prepares, or what a run ending at its coverage exit did not
/// run; the reviewer's allowed list read first either way, as the composition's line and the report
/// of a run ending here name what it cuts (realm @nick/craft, node #844).
fn prepare_or_end(
    cwd: &Path,
    (dir, profiles): (&Path, &[Profile]),
    (opts, taken): (&StartOptions, &dyn Fn()),
    run: &mut RunState,
) {
    allowed::read(cwd, opts, profiles, run);
    if let Some(exit) = &run.exit {
        run.not_run.extend(exit.not_run.clone());
        return;
    }
    run.rounds.narrow = crate::narrow::begin(&mut run.chain, &run.diff);
    taken();
    prepare(cwd, (dir, profiles), opts, run);
    // A red gate blocks before any lens, as `gateFailedExit` does.
    run.exit = run.gate.exit();
}

/// The coverage exit of a new `run` over `profiles`, `based` when its base was given or it
/// re-reviews; a runbook the signal could not read holds a run that would end with nothing to
/// review at Warning: what went unread is no approval. A run with nothing changed since the round
/// it builds on ends at that round's verdict instead, at most Warning (realm @nick/craft, node
/// #1054); one with nothing but a rebase since judges the open findings alone (node #1059).
fn coverage_exit(run: &RunState, profiles: &[Profile], based: bool) -> Option<coverage::Exit> {
    if let Some(exit) = rereview::unchanged::exit(&run.chain) {
        return Some(exit);
    }
    if let Some(exit) = rereview::rebased_exit(run) {
        return Some(exit);
    }
    let exit = coverage::exit(
        &run.diff,
        run.tracks.len(),
        &coverage::supported(profiles),
        based,
    );
    coverage::held(exit, &run.capped)
}

/// Each profile's part of the changed files of `diff`, made in the checkout `cwd` is in, the files
/// no profile covers that carry something to review, and the runbook signal's reading: its notes,
/// and the Markdown files it could not read, each a coverage gap. Whether a Markdown file's change touches an operator step is
/// read from the working tree ([`crate::runbook`]).
pub(crate) fn tracks_of(
    cwd: &Path,
    diff: &crate::git::Diff,
    profiles: &[Profile],
) -> (Vec<Track>, Vec<String>, crate::runbook::Taken) {
    let files = &diff.files;
    let candidates: Vec<String> = files
        .iter()
        .filter(|f| profiles.iter().any(|p| p.detect.steps && p.covers(f)))
        .cloned()
        .collect();
    let runbooks = crate::runbook::taken(cwd, diff.since(), &candidates);
    let tracks: Vec<Track> =
        coverage::assign_change(files, profiles, &|f| runbooks.files.contains(f))
            .into_iter()
            .filter_map(|(i, files)| Some(Track::new(&profiles.get(i)?.id, files)))
            .map(|mut t| {
                // A renamed runbook is read at both its paths, so its lens sees the rename and the
                // steps it removed, not a file wholly added.
                let old = t
                    .files
                    .iter()
                    .filter_map(|f| runbooks.renamed.get(f).cloned());
                t.renamed_from = old.collect();
                t
            })
            .collect();
    let taken = |f: &str| tracks.iter().any(|t| t.files.iter().any(|x| x == f));
    let uncovered = coverage::uncovered(files, taken);
    (tracks, uncovered, runbooks)
}

/// The repository's top when `cwd`, the checkout `repo` names, is below it; else empty. A top git
/// cannot name leaves it empty too: the run then reads its paths from `repo`, as it did before it
/// kept the top, and says nothing more of it.
fn top_below(cwd: &Path, repo: &str) -> String {
    let top = crate::git::toplevel(cwd).map_or_default(|t| t.display().to_string());
    if top == repo { String::new() } else { top }
}

/// The coverage gaps a run opens with: the runbook signal's, `runbooks`, which say why a Markdown
/// file went unread, then every changed file of `diff` no track took, whatever it holds (realm
/// @nick/craft, node #934).
fn capped_of(diff: &crate::git::Diff, tracks: &[Track], runbooks: Vec<String>) -> Vec<String> {
    let taken = |f: &str| tracks.iter().any(|t| t.files.iter().any(|x| x == f));
    let unread = coverage::unread(&diff.files, taken);
    let gap = (!unread.is_empty()).then(|| crate::gaps::unread(&unread));
    runbooks.into_iter().chain(gap).collect()
}

/// The prose the profile taking the rest took ([`coverage::is_prose`]): its lenses are told to read
/// it as claims about the code (realm @nick/craft, node #934).
fn prose_of(tracks: &[Track], profiles: &[Profile]) -> Vec<String> {
    let rest = |id: &str| profiles.iter().any(|p| p.id == id && p.detect.rest);
    tracks
        .iter()
        .filter(|t| rest(&t.profile))
        .flat_map(|t| t.files.iter().filter(|f| coverage::is_prose(f)).cloned())
        .collect()
}

/// The repository `opts` names, made canonical.
fn repo_of(opts: &StartOptions) -> Result<std::path::PathBuf, StepError> {
    opts.cwd.canonicalize().map_err(|source| StepError::NoRepo {
        path: opts.cwd.clone(),
        source,
    })
}

/// The new run's first step: its tasks, or, with none to run, the run ended at once (with nothing
/// found, so nothing to post).
fn first_step(dir: &Path, run: &mut RunState) -> Result<Value, Error> {
    if run.tasks.is_empty() {
        if run.chain.unchanged.is_some() {
            // Nothing changed since the prior round: no memory judge either, its findings carried
            // as it left them (realm @nick/craft, node #1054).
            crate::phases::finish(dir, run)?;
        } else if run.exit.is_some() {
            hold_covers(run);
            settle_memory(dir, run)?;
        } else {
            // No scout to wait on: the reviewer's allowed list names no lens of any part (realm
            // @nick/craft, node #844), so the plans are made at once.
            crate::phases::advance(dir, run)?;
        }
    }
    save_and_next(dir, run, &Said::default(), Aside::default())
}

/// Takes the answers to the pending tasks of the run in `dir` and hands out what comes next. The
/// answers are read from the files their agents wrote (`handoff`), or taken from `given`, a map by
/// task id, when the host passes them itself.
///
/// # Errors
/// When the run is done, a given answer names no pending task, or the state or a file cannot be read
/// or written.
pub fn submit(dir: &Path, given: Option<&Map<String, Value>>) -> Result<Value, Error> {
    submit_noting(dir, given, &[])
}

/// [`submit`], keeping `degraded`: how the host ran this step's tasks weaker than asked (a task
/// run without the agent it named), each note once, for the report and the finished step.
///
/// # Errors
/// As [`submit`].
pub fn submit_noting(
    dir: &Path,
    given: Option<&Map<String, Value>>,
    degraded: &[String],
) -> Result<Value, Error> {
    submit_with(
        dir,
        given,
        &Said {
            degraded,
            ..Said::default()
        },
    )
}

/// What the host says beside its answers.
#[derive(Debug, Clone, Copy, Default)]
pub struct Said<'a> {
    /// How it ran this step's tasks weaker than asked, as [`submit_noting`] keeps them.
    pub degraded: &'a [String],
    /// The account's usage limit, in the words an agent's error or short answer gave it: the run
    /// stops at once, keeping the answers that came in ([`crate::stop`]).
    pub limit: Option<&'a str>,
    /// The host resumes a run it lost (`--resume`: a stop it could not report, an interrupted
    /// host): an answer missing now is the round's agents never run, not a failed attempt, so its
    /// task is handed out again uncounted, and no dead round is read from it.
    pub resume: bool,
    /// How the defects of a run this submit finishes are posted on the PR; `None`, with gh on
    /// craft's own PATH within the default budget.
    pub post: Option<&'a PostSetup>,
    /// The tasks whose agents the host abandoned at their deadline (`--abandoned`): each fails at
    /// once, never handed out again, and an answer its agent writes later is never read.
    pub abandoned: &'a [String],
    /// What each task that gave no answer last wrote, as `<task id>=<line>` (`--died`): a round
    /// that dies whole names what its agents said, not a guess ([`crate::stop`]).
    pub died: &'a [String],
    /// The error each task that gave no answer met as its host reported it, as `<task id>=<line>`
    /// (`--host-error`): its failure names it rather than only the missing answer (realm
    /// @nick/craft, node #639).
    pub host_errors: &'a [String],
}

/// [`submit`] with what the host `said`. A stopped run is resumed by a submit without a limit —
/// `--resume`, as its stop says; the binary refuses a plain one for a run that files its telemetry
/// (`bin/craft`, `refuse_folded`) — its held tasks handed out again, and nothing read for them. A resume — of a stopped run, or
/// `said.resume` — goes on only over the tree the run started on ([`crate::resume`]).
///
/// # Errors
/// As [`submit`], and [`StepError::Moved`] or [`StepError::Changed`] for a resume over another
/// tree.
pub fn submit_with(
    dir: &Path,
    given: Option<&Map<String, Value>>,
    said: &Said<'_>,
) -> Result<Value, Error> {
    let mut run = state::load(dir)?;
    if run.phase == Phase::Done {
        return Err(StepError::Done(dir.to_owned()).into());
    }
    keep_base(&mut run);
    if said.resume || (run.stopped.is_some() && said.limit.is_none()) {
        crate::resume::unmoved(&run)?;
        if let Some(depth) = &mut run.chain.depth {
            depth.resumed = true;
        }
    }
    if run.stopped.is_some() && said.limit.is_some() {
        return stop::step(dir, &run);
    }
    // The notes a round left unsubmitted come first, before this submit's (realm @nick/craft,
    // node #752); forgotten only once the state holding them is saved.
    take::note(&mut run.degraded, &noted::kept(dir)?);
    take::note(&mut run.degraded, said.degraded);
    if run.stopped.is_some() {
        run.stopped = None;
        if given.is_none() {
            let next = save_and_next(dir, &mut run, said, Aside::default())?;
            noted::forget(dir);
            return Ok(next);
        }
    }
    if let Some(id) = take::unknown(&run.tasks, given) {
        return Err(StepError::UnknownTask(id.clone()).into());
    }
    // The refused answer files are moved aside only once the state saying why is saved.
    let mut aside = Aside::default();
    let before = crate::task_ledger::pending(&run);
    take::abandon(dir, &mut run.tasks, said.abandoned, &mut aside)?;
    stop::open(&mut run);
    stop::hear(&mut run, said.died);
    let hold = Hold::of(said.limit.is_some(), said.resume);
    run.watch.live |= take::take_pending(dir, &mut run.tasks, given, hold, &mut aside)?;
    take::name_host_errors(&mut run.tasks, said.host_errors);
    crate::task_ledger::settle(dir, &mut run, &before);
    crate::read::keep(dir, &mut run, &before);
    move_on(dir, &mut run, said)?;
    crate::task_ledger::verified(dir, &mut run);
    let next = save_and_next(dir, &mut run, said, aside)?;
    noted::forget(dir);
    Ok(next)
}

/// Keeps a delta's synthetic base as a step takes up the run, before anything of the step reads
/// it — made again when it is gone, a run stopped past the week; one the run cannot make or keep
/// is said as degraded, the run reading on from the commit it has (realm @nick/craft, node #923).
pub(crate) fn keep_base(run: &mut RunState) {
    let repo = std::path::PathBuf::from(&run.context.repo);
    if let Err(why) = crate::git::across::touch(&repo, &run.diff)
        && !run.degraded.contains(&why)
    {
        run.degraded.push(why);
    }
}

/// Posts a run that finished on its PR when it was asked to, writes the pending tasks and the
/// state, then moves the answers this submit refused aside (`aside`), and says what comes next:
/// the stop, when the run stopped.
fn save_and_next(
    dir: &Path,
    run: &mut RunState,
    said: &Said<'_>,
    aside: Aside,
) -> Result<Value, Error> {
    save_and_next_with(dir, run, said, aside, &state::save)
}

/// The state's writer of a step.
type Save<'a> = &'a dyn Fn(&Path, &RunState) -> Result<(), state::StateError>;

/// [`save_and_next`], the state written by `save`.
fn save_and_next_with(
    dir: &Path,
    run: &mut RunState,
    said: &Said<'_>,
    aside: Aside,
    save: Save<'_>,
) -> Result<Value, Error> {
    // The step moves the run on: the save that commits it clears a recovery's stop mark, and the
    // mark of a segment a resume set aside.
    run.recovered_stop = None;
    run.aside.clear();
    let setup = said.post.cloned().unwrap_or_default();
    crate::prompts::skills::keep_unresolved(run);
    publish::deliver(dir, run, &setup)?;
    handoff::mark_inline_only(run)?;
    handoff::write_pending(dir, run)?;
    save(dir, run)?;
    set_aside(dir, run, aside, save)?;
    if run.stopped.is_some() {
        return stop::step(dir, run);
    }
    next(dir, run)
}

/// Moves the refused answers aside once the state counting their refusal is saved. One that cannot
/// be moved stays where its agent wrote it, and the run notes it, saved again with `save`.
///
/// # Errors
/// When that second save fails while the run goes on with a pending task's file left in place:
/// the submit fails loudly. A file left there that the first save's `Task::counted` names is
/// known by its print when read again: set aside uncounted the first time; found there once more,
/// counted as a missing answer after a round that ran, held uncounted by a resume or the host's
/// limit. A file read with no print (unreadable) is not known, and its next read is taken as a new
/// answer. Once the run is done or stopped, or only settled tasks' files stay, the note is
/// information alone: a failed save of it is let go, so the finished or stopped step is still
/// returned and filed.
fn set_aside(dir: &Path, run: &mut RunState, aside: Aside, save: Save<'_>) -> Result<(), Error> {
    let unmoved = aside.apply();
    if unmoved.is_empty() {
        return Ok(());
    }
    let (notes, pending_left) = craft_step::left::left(&unmoved, |id| pending(run, id));
    let goes_on = run.stopped.is_none() && pending_left;
    take::note(&mut run.notes, &notes);
    match save(dir, run) {
        Err(e) if goes_on => Err(e.into()),
        Ok(()) | Err(_) => Ok(()),
    }
}

/// The task `id` while the run still waits for its answer.
fn pending<'a>(run: &'a RunState, id: &str) -> Option<&'a state::Task> {
    run.tasks
        .iter()
        .find(|t| t.id == id)
        .filter(|t| run.phase != Phase::Done && t.pending())
}

/// What the host is to do next: the pending tasks, or the finished run's report, verdict and what
/// its run record carries (`finished`). Each names the head the run read, for the host's start
/// checkpoint.
fn next(dir: &Path, run: &RunState) -> Result<Value, Error> {
    match &run.verdict {
        Some(v) if run.phase == Phase::Done => Ok(finished::step(dir, run, v)),
        Some(_) | None => {
            let mut step = craft_step::wire::pending_step(dir, &run.tasks)?;
            if let Some(obj) = step.as_object_mut() {
                obj.insert("repo".into(), json!(run.context.repo));
                obj.insert("phase".into(), json!(run.phase));
            }
            finished::name_chain(&mut step, run);
            finished::name_worktree(&mut step, run);
            Ok(step)
        }
    }
}

#[cfg(test)]
mod aside_tests;
#[cfg(test)]
mod recovered_tests;
