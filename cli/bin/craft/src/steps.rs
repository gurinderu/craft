//! `craft review start | submit | status`: the step protocol (realm @nick/craft, node #453) on the
//! command line. Each prints one JSON value on stdout; an error is one line on stderr and a
//! non-zero exit (`main`).

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use craft_review::{filing, prompts, status, step};
use serde_json::{Map, Value, json};

use crate::review::find_craft_root;

/// `craft review start` as the command line takes it: the run's options, and how its step is
/// printed.
#[derive(Debug, clap::Args)]
pub struct StartCommand {
    #[command(flatten)]
    pub start: StartArgs,
    #[command(flatten)]
    pub paging: crate::paged::Paging,
    /// The review engine's arguments, a JSON object, as a file or `-` for stdin: the run's options
    /// taken from them, judged as the engine takes them (`crate::engine_args`), in place of
    /// the flags they stand for.
    #[arg(long, value_name = "FILE", conflicts_with_all = [
        "cwd", "base", "depth", "fresh", "delta", "full_every", "strict", "all_lenses", "prior_decisions",
        "no_recall", "recall_degraded", "no_gate", "gate_from", "extra_lenses", "unit_scope",
        "path", "comment", "optional", "nested", "pr", "via",
    ])]
    pub engine_args: Option<PathBuf>,
}

#[derive(Debug, clap::Args)]
pub struct StartArgs {
    /// The repository to review.
    #[arg(long, default_value = ".")]
    pub cwd: PathBuf,
    /// What the changes are measured against; the merge-base with origin's default branch when
    /// absent.
    #[arg(long)]
    pub base: Option<String>,
    /// Where the run keeps its state; a new directory under ~/.craft/runs/cli when absent.
    #[arg(long)]
    pub run_dir: Option<PathBuf>,
    /// craft's plugin root, named in the prompts; found above the executable when absent.
    #[arg(long, env = "CRAFT_ROOT")]
    pub craft_root: Option<PathBuf>,
    /// `light`: the diff-scoped lenses, one round, only Medium and above verified (and a weak
    /// assertion naming its regression, for the change's promise); `full`: the whole review.
    /// Absent, full, but light on a `--delta` round.
    #[arg(long, value_enum)]
    pub depth: Option<Depth>,
    /// Start a new chain of review rounds: build on no earlier round of this branch.
    #[arg(long)]
    pub fresh: bool,
    /// The run reviews only the fix commits since an earlier review (its base that review's
    /// commit): a delta round, whose clean verdict is a Warning, never Approve.
    #[arg(long)]
    pub delta: bool,
    /// Every this-many-th round of a branch's chain reviews the whole diff again rather than the
    /// fix commits since the prior round; 0, never. With 2 or more, after a finished round and with
    /// commits since its head, that re-read runs light whatever `--depth` asks, and with nothing new
    /// it waits for a round with something new; otherwise a round that reads keeps the depth asked.
    /// With 1 every run reads the whole diff, at the depth asked.
    #[arg(long, default_value_t = 3)]
    pub full_every: u32,
    /// The agent budget of the lens rounds: a later round whose lens tasks would take them past it
    /// is not bought, and the rounds end on what they found; when absent, the first round's lens
    /// tasks plus those of them a later round may send again (twice the first round when every
    /// lens may run again).
    #[arg(long, value_parser = clap::value_parser!(u32).range(1..))]
    pub lens_agents: Option<u32>,
    /// Where the earlier runs a re-review builds on are looked for; the run directory's parent
    /// (~/.craft/runs/cli by default) when absent.
    #[arg(long)]
    pub runs: Option<PathBuf>,
    /// Strict mode: a confirmed maintainability finding at Medium or above is a presumptive
    /// blocker, and the maintainability lens always runs.
    #[arg(long)]
    pub strict: bool,
    /// Every lens of the profiles, whatever the reviewer's profile turns off or holds to the
    /// first round: the release's full review, which rechecks what a reviewer turned off.
    #[arg(long)]
    pub all_lenses: bool,
    /// The launcher's own decision, question and rule records (`priorDecisions`), a JSON list, as
    /// a file or `-` for stdin; they add to what the run recalls from the project's memory.
    #[arg(long)]
    pub prior_decisions: Option<PathBuf>,
    /// `--prior-decisions` as `review run` read it ahead; the start reads it itself when absent.
    #[arg(skip)]
    pub prior_decisions_read: Option<Result<Value, String>>,
    /// Recall nothing from the project's memory: only the records `--prior-decisions` passes
    /// apply (a launcher that recalled them itself).
    #[arg(long)]
    pub no_recall: bool,
    /// Why the launcher's recall may not have read the whole store (its backend query failed, its
    /// answer was truncated, its agent gave none): the run names it and reads as degraded. Only
    /// as `--recall-degraded=<text>`, so a text that starts with `-` is never read as a flag, nor
    /// the next flag as its text; a blank text is refused.
    #[arg(long, requires = "no_recall", require_equals = true, value_parser = recall_note)]
    pub recall_degraded: Option<String>,
    /// Run no mechanical gate: clippy and `nix flake check` build the branch's code (build scripts,
    /// proc macros, flake checks and a flake dev shell's `shellHook` run as you), so skip them for a branch you do not trust; the report
    /// names the gate as skipped.
    #[arg(long)]
    pub no_gate: bool,
    /// Take the gate `craft review gate` ran once for the whole change and kept in this directory,
    /// rather than run one: its tool seeds on this run's files reach the lenses, and the report's
    /// Gate section says where it came from. A result for another HEAD or merge-base is not used.
    #[arg(long, conflicts_with = "no_gate")]
    pub gate_from: Option<PathBuf>,
    /// The repository's own reviewing agents to run as extra lenses, each over the whole change:
    /// their names, separated by commas or spaces, or `off`. Absent, a light pass discovers them
    /// among the agents the session's project declares under `.claude/agents` (when `--cwd` is that
    /// project or one of its worktrees) and a full review or a `--delta` round runs none.
    #[arg(long)]
    pub extra_lenses: Option<String>,
    /// Unit mode, experimental and off by default: each sliceable lens confined to a batch of the
    /// crates the change touches, a contract lens per touched crate, and a coordinator after the
    /// rounds that answers the lenses' questions about other crates and judges the seam between
    /// them; a change it cannot slice runs in the normal mode with a warning saying why.
    #[arg(long)]
    pub unit_scope: bool,
    /// Review only the change under this directory (or file) of the repository, as a crate of an
    /// audit is reviewed: repository-relative, or absolute inside the repository. A run of one
    /// path builds only on an earlier round of the same path.
    #[arg(long)]
    pub path: Option<String>,
    /// Publish the findings on the checked-out branch's pull request when the run finishes: the
    /// defects posted as review comments with `gh` (one already there with the craft-finding
    /// marker is not posted again), the doubtful ones listed in the report for the reviewer.
    #[arg(long)]
    pub comment: bool,
    /// The optional pass, off by default: `all`, or the optional lenses to run, separated by
    /// commas (`api-idioms`, or qualified by its profile, `rust-api-idioms`). A name that is no
    /// optional lens is named in the report; the recognised ones still run.
    #[arg(long, value_name = "all|lens,…")]
    pub optional: Option<String>,
    /// A parent engine launched this run (a per-crate review of its): it builds on no earlier
    /// round of the branch and files no round record, so a later run of the same path reviews it
    /// whole again.
    #[arg(long)]
    pub nested: bool,
    /// The pull request under review, whose head HEAD must be or hold: from a HEAD that does not
    /// hold it, craft fetches the head and reviews it in its own detached worktree, one per head and
    /// never moved, `~/.craft/worktrees/<repo key>/pr-<N>-<head>`, refusing the run before any task
    /// only where it cannot get the head there (realm `@nick/craft`, node #517). The gate and, on
    /// OpenCode or the claude-code backend, the host's own project config at the PR's head (its
    /// plugins, hooks, MCP servers) run the PR's code: review a PR you do not trust with
    /// `--no-gate` and on neither. On a detached HEAD its head branch keys the chain of review rounds. Absent, gh is
    /// asked for the open pull request whose head is HEAD.
    #[arg(long, value_name = "NUMBER")]
    pub pr: Option<u64>,
    /// File the run's telemetry under this craft version, as the review engine's own run: a
    /// checkpoint as each phase ends and the run record when it finishes, written into the run
    /// store (`~/.craft/runs`) by the binary itself. Absent, nothing is filed.
    #[arg(long, value_name = "CRAFT_VERSION")]
    pub record: Option<String>,
    /// The host the run's tasks run in, as its record names it (`runtime`): `craft review run`
    /// sets its backend; absent, the record names `claude-code`, whose engine drives `start` itself.
    #[arg(skip)]
    pub runtime: Option<String>,
    /// The models `craft review run` told that host to run the tasks on; absent, none were named,
    /// or the host drives `start` itself.
    #[arg(skip)]
    pub models: Option<String>,
    /// The command that drives the run when `craft review run` does, which its resume lines name
    /// (realm @nick/craft, node #856); absent, the step protocol's own.
    #[arg(skip)]
    pub driven: Option<craft_step::stop::Driven>,
    /// The parent engine a nested run's record is filed under.
    #[arg(long, requires = "record")]
    pub via: Option<String>,
    /// The craft plugin root the run's records are stamped with (`craftCommit`, its commit when it
    /// is a checkout), when it is not the one the prompts name (`--craft-root`, else the one above
    /// the binary). It names nothing in the prompts, and the run files without it.
    #[arg(long, requires = "record")]
    pub record_root: Option<PathBuf>,
}

/// How deep a review goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Depth {
    Full,
    Light,
}

#[derive(Debug, clap::Args)]
pub struct SubmitArgs {
    /// The run directory `start` printed.
    #[arg(long)]
    pub run: PathBuf,
    /// A JSON object of answers by task id, as a file or `-` for stdin, in place of the answer
    /// files the tasks' agents wrote under the run's `answers/`.
    #[arg(long)]
    pub answers: Option<PathBuf>,
    /// How the host ran this step's tasks weaker than asked (a task run without the agent it
    /// named); repeatable. Each is kept and named in the report and the finished step.
    #[arg(long)]
    pub degraded: Vec<String>,
    /// The account's usage limit, as an agent's error or short answer said it: the run keeps the
    /// answers that came in and stops, INCOMPLETE, with its unanswered tasks held; once the limit
    /// resets, `--resume` goes on with the run.
    #[arg(long)]
    pub limit: Option<String>,
    /// The host resumes a run it lost (a stop it could not report, an interrupted host): an answer
    /// missing now is handed out again rather than counted as a failed attempt.
    #[arg(long)]
    pub resume: bool,
    /// A task whose agent the host abandoned at its deadline; repeatable. It fails at once and is
    /// not handed out again, and an answer its agent writes later is never read.
    #[arg(long)]
    pub abandoned: Vec<String>,
    /// The error a task that gave no answer met, as its host reported it, as `<task id>=<line>`;
    /// repeatable. The task's failure names it rather than only the missing answer.
    #[arg(long = "host-error")]
    pub host_errors: Vec<String>,
    /// What a task that gave no answer last wrote, as `<task id>=<line>`; repeatable. A round whose
    /// agents all died names what most of them said rather than a guess.
    #[arg(long)]
    pub died: Vec<String>,
    /// What the Claude Code driver saw of this round's tasks, as one JSON object
    /// (`craft_step::claude::observed`): the binary derives from it the degraded notes, the tasks
    /// abandoned at their deadline and the agents that could not launch.
    #[arg(long)]
    pub observed: Option<String>,
    /// For the run's telemetry (`start --record`): the task agents the host has dispatched so far.
    #[arg(long)]
    pub agents: Option<u64>,
    /// For the run's telemetry: the output tokens the host reports — with `--output-tokens-scope
    /// turn-delta`, the turn's shared pool grown while its engine ran; without it, an older host's
    /// session total.
    #[arg(long)]
    pub output_tokens: Option<u64>,
    /// What `--output-tokens` counts, stamped on the record as `outputTokensScope`: `turn-delta`,
    /// the turn's shared pool grown while the host's engine ran. Without it the record carries no
    /// scope, as an older host's session total does.
    #[arg(long, value_parser = ["turn-delta"], requires = "output_tokens")]
    pub output_tokens_scope: Option<String>,
    /// The craft plugin root the run's records are stamped with, for a run whose telemetry knows
    /// none (started with none known, or its own uninstalled): kept from now on. It names nothing
    /// in the prompts.
    #[arg(long)]
    pub record_root: Option<PathBuf>,
    #[command(flatten)]
    pub paging: crate::paged::Paging,
}

#[derive(Debug, clap::Args)]
pub struct StatusArgs {
    /// The run directory `start` printed.
    #[arg(long)]
    pub run: PathBuf,
    /// Only what no finding count grows: the phase, round, verdict, verdict line, report and
    /// whether the record is filed, without the finished step the status embeds.
    #[arg(long)]
    pub brief: bool,
    #[command(flatten)]
    pub paging: crate::paged::Paging,
}

#[derive(Debug, clap::Args)]
pub struct GateArgs {
    /// The repository whose change is gated.
    #[arg(long, default_value = ".")]
    pub cwd: PathBuf,
    /// What the changes are measured against; the merge-base with origin's default branch when
    /// absent.
    #[arg(long)]
    pub base: Option<String>,
    /// Where the tools' output is kept; a new directory under ~/.craft/runs/cli when absent.
    #[arg(long)]
    pub dir: Option<PathBuf>,
    /// The review engine's arguments, a JSON object, as a file or `-` for stdin: the repository and
    /// base taken from them, refused unless they ask for the gate alone (`gateOnly=true`).
    #[arg(long, value_name = "FILE", conflicts_with_all = ["cwd", "base"])]
    pub engine_args: Option<PathBuf>,
}

/// `value` on stdout as one JSON line, as the host is handed it ([`crate::printed::write_line`]).
pub(crate) fn print(value: &Value) -> Result<ExitCode> {
    crate::printed::write_line(&mut std::io::stdout().lock(), value)?;
    Ok(ExitCode::SUCCESS)
}

/// Whole milliseconds, saturated.
fn ms(d: std::time::Duration) -> u64 {
    u64::try_from(d.as_millis()).unwrap_or(u64::MAX)
}

/// A step stamped with the wall clock the host has none of (the workflow sandbox reads no clock):
/// `at`, when it was printed, and `took`, how long this command ran, both in milliseconds, from
/// which the host tells its runtime figures apart by phase.
pub(crate) fn stamped(mut step: Value, began: Instant) -> Value {
    // 0 on a clock set before the epoch: the host then reads no wall time from it.
    let at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or_default(ms);
    if let Some(obj) = step.as_object_mut() {
        obj.insert("at".into(), Value::from(at));
        obj.insert("took".into(), Value::from(ms(began.elapsed())));
    }
    step
}

/// A fresh run directory under `~/.craft/runs/cli`, named by the time and this process.
pub(crate) fn default_run_dir() -> Result<PathBuf> {
    run_dir_in(craft_store::read::home())
}

/// [`default_run_dir`] under `home` — the home the run store is under, so the two never split.
fn run_dir_in(home: Option<PathBuf>) -> Result<PathBuf> {
    let home = home.context("neither HOME nor the passwd entry names a home; pass --run-dir")?;
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or_default(|d| d.as_secs());
    Ok(Path::new(&home)
        .join(".craft/runs/cli")
        .join(format!("{secs}-{}", std::process::id())))
}

pub fn start(args: &StartCommand) -> Result<ExitCode> {
    let step = start_step(
        &args.start,
        &craft_review::cancel::Cancel::default(),
        &|| {},
    )?;
    crate::paged::print(
        &crate::observed::planned(step, true, Vec::new()),
        &args.paging,
    )
}

/// The step `start` prints, its telemetry opened when `--record` asks for it.
pub(crate) fn start_step(
    args: &StartArgs,
    cancel: &craft_review::cancel::Cancel,
    taken: &dyn Fn(),
) -> Result<Value> {
    let began = Instant::now();
    let given_prior_decisions = args
        .prior_decisions_read
        .clone()
        .or_else(|| prior_decisions(args));
    if args.prior_decisions.is_some()
        && let Some(Err(why)) = given_prior_decisions.as_ref().map(check_prior_decisions)
    {
        return Err(craft_review::Error::from(step::StepError::Refused(why)).into());
    }
    let root = args.craft_root.clone().or_else(find_craft_root);
    let (craft_root, craft_version) = match root {
        Some(r) => match prompts::craft_root_near(&r) {
            Some((root, version)) => (Some(root), version),
            None => (Some(r.display().to_string()), None),
        },
        None => (None, None),
    };
    let run_dir = match &args.run_dir {
        Some(d) => d.clone(),
        None => default_run_dir()?,
    };
    let lenses = lenses_of(&args.cwd);
    let allowed = profile_section(&args.cwd, craft_review::project::allowed::of);
    let allowed_from = profile_section(&args.cwd, craft_review::project::allowed::from);
    let project = profile_section(&args.cwd, craft_review::project::properties::of);
    let (light, extra_lenses) = round_depth(args);
    let opts = step::StartOptions {
        cwd: args.cwd.clone(),
        base: args.base.clone(),
        run_dir: std::path::absolute(&run_dir)
            .with_context(|| format!("resolving {}", run_dir.display()))?,
        craft_root,
        craft_version,
        light,
        fresh: args.fresh,
        delta: args.delta,
        full_every: args.full_every,
        lens_agents: args.lens_agents,
        runs: args.runs.clone(),
        strict: args.strict,
        all_lenses: args.all_lenses,
        lenses: lenses.clone().unwrap_or_default(),
        lenses_unread: lenses.err().unwrap_or_default(),
        allowed: allowed.clone().unwrap_or_default(),
        allowed_unread: allowed.err().unwrap_or_default(),
        allowed_from: allowed_from.clone().unwrap_or_default(),
        allowed_from_unread: allowed_from.err().unwrap_or_default(),
        project: project.clone().unwrap_or_default(),
        project_unread: project.err().unwrap_or_default(),
        recall: !args.no_recall,
        recall_degraded: args.recall_degraded.clone(),
        prior_decisions: given_prior_decisions,
        sources: crate::init::sources_setup(),
        gate: (!args.no_gate).then(|| craft_review::gate::GateSetup {
            projects: crate::init::projects_dir(),
            ..craft_review::gate::GateSetup::default()
        }),
        mutants: (!args.no_gate).then(|| mutants_setup(&args.cwd)).flatten(),
        gate_from: args
            .gate_from
            .as_deref()
            .map(std::path::absolute)
            .transpose()
            .context("resolving --gate-from")?,
        extra_lenses,
        session: None,
        unit_scope: args.unit_scope,
        path: args.path.clone(),
        comment: args.comment,
        optional: args.optional.clone(),
        nested: args.nested,
        pr: args.pr,
        chain_gh: Some(craft_review::publish::PostSetup::default()),
        worktrees: crate::init::worktrees_dir(),
        runtime: args.runtime.clone(),
        models: args.models.clone(),
        driven: args.driven.clone(),
        cancel: cancel.clone(),
    };
    let step = stamped(step::start_watched(&opts, taken)?, began);
    Ok(match &args.record {
        Some(version) => opened(
            &opts.run_dir,
            version,
            (args.via.as_deref(), args.record_root.as_deref()),
            args.runtime.as_deref(),
            step,
        ),
        None => step,
    })
}

/// Whether the run is light, and the extra lenses it asks for: a delta round whose caller names
/// neither goes light and without the repository's own reviewers, every other run full by default
/// (realm @nick/craft, node #594); a named depth or extra lenses win.
fn round_depth(args: &StartArgs) -> (bool, Option<String>) {
    let light = args.depth.map_or(args.delta, |d| d == Depth::Light);
    let extra = args.extra_lenses.clone();
    (light, extra.or_else(|| args.delta.then(|| "off".into())))
}

/// `craft review gate`: the mechanical gate alone, printed as one JSON value
/// ([`craft_review::gate::alone::alone`]); a red gate is an outcome, not an error, so it exits 0.
pub fn gate(args: &GateArgs) -> Result<ExitCode> {
    let began = Instant::now();
    let dir = match &args.dir {
        Some(d) => d.clone(),
        None => default_run_dir()?,
    };
    let dir = std::path::absolute(&dir).with_context(|| format!("resolving {}", dir.display()))?;
    let setup = craft_review::gate::GateSetup {
        projects: crate::init::projects_dir(),
        ..craft_review::gate::GateSetup::default()
    };
    let out = craft_review::gate::alone::alone(&args.cwd, args.base.as_deref(), &dir, &setup)?;
    print(&stamped(out, began))
}

/// The harness session the host runs in, stamped on the run's telemetry.
pub(crate) fn session() -> String {
    std::env::var("CLAUDE_CODE_SESSION_ID").unwrap_or_default()
}

/// The started `step` with its telemetry opened: the start checkpoint written, and the record when
/// the run ended at once. Its records are stamped with `record_root` when that is a plugin root,
/// else the root the prompts name, else one found ([`filing_root`]).
fn opened(
    run: &Path,
    version: &str,
    (via, record_root): (Option<&str>, Option<&Path>),
    runtime: Option<&str>,
    step: Value,
) -> Value {
    let filing = match craft_review::state::load(run) {
        Ok(state) => {
            let mut ctx = filing::Ctx::of(&state, version, via.unwrap_or_default());
            runtime.unwrap_or_default().clone_into(&mut ctx.runtime);
            let given = record_root.and_then(|r| std::path::absolute(r).ok());
            ctx.root = filing::found_root([given])
                .or(ctx.root)
                .or_else(|| filing_root(None));
            filing::open(
                run,
                ctx,
                &session(),
                &step,
                &crate::filing_worker::BoundedWriter,
            )
        }
        Err(e) => {
            json!({"runDir": "", "rejoin": false, "lost": [format!("the run's telemetry — {e}")]})
        }
    };
    filing::with_filing(step, filing)
}

/// The plugin root the run's records are stamped with when the run knows none: the one `given`,
/// the plugin root above the binary, the one the harness names (`CLAUDE_PLUGIN_ROOT`), else this
/// version's installed copy ([`installed_copy`]) — the first that is a plugin root; `None`, and the
/// records name no craft commit.
pub(crate) fn filing_root(given: Option<&Path>) -> Option<String> {
    let env = |k| {
        std::env::var_os(k)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    let given = given.and_then(|g| std::path::absolute(g).ok());
    let installed = installed_copy(env("CLAUDE_CONFIG_DIR"), env("HOME"));
    filing::found_root([
        given,
        find_craft_root(),
        env("CLAUDE_PLUGIN_ROOT"),
        installed,
    ])
}

/// This binary's version of the review's plugin as Claude Code installs it, under `config` (the
/// session's `CLAUDE_CONFIG_DIR`) else `home`'s `.claude`: the last place every plugin script is looked for
/// (integrations/shared/plugin-script.mjs), so a fetched binary under no plugin finds its root without the engine's
/// locate step (realm @nick/craft, node #524). The first of the plugin's names whose copy holds the
/// review's skills: an empty plugin under one does not end the search. A miss is ordinary.
pub(crate) fn installed_copy(config: Option<PathBuf>, home: Option<PathBuf>) -> Option<PathBuf> {
    let config = config.or_else(|| home.map(|h| h.join(".claude")))?;
    craft_step::claude::plugin::installed(env!("CARGO_PKG_VERSION"))
        .map(|copy| config.join(copy))
        .find(|copy| prompts::plugin_root_at(copy).is_some_and(|r| prompts::holds_skills(&r)))
}

/// The launcher's list `--prior-decisions` names, when it names one.
pub(crate) fn prior_decisions(args: &StartArgs) -> Option<Result<Value, String>> {
    args.prior_decisions
        .as_deref()
        .map(|p| json_input(p).map_err(|e| format!("{e:#}")))
}

/// Validates `--prior-decisions` read from the CLI flag: returns the refusal reason when reading
/// the file failed or its JSON failed [`craft_review::memory::validate_prior_decisions`].
pub(crate) fn check_prior_decisions(read: &Result<Value, String>) -> Result<(), String> {
    match read {
        Err(why) => Err(format!("--prior-decisions could not be read: {why}")),
        Ok(val) => craft_review::memory::validate_prior_decisions(val)
            .map_err(|problems| format!("invalid --prior-decisions: {}", problems.join("; "))),
    }
}

/// A JSON value the host passes, as a file or `-` for stdin.
pub(crate) fn json_input(path: &Path) -> Result<Value> {
    let text = text_input(path)?;
    serde_json::from_str(&text).with_context(|| format!("{} is not JSON", path.display()))
}

/// The text of the file at `path`, or of stdin for `-`.
pub(crate) fn text_input(path: &Path) -> Result<String> {
    if path.as_os_str() == "-" {
        let mut s = String::new();
        std::io::stdin()
            .read_to_string(&mut s)
            .context("reading stdin")?;
        Ok(s)
    } else {
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))
    }
}

/// The answers a host passes itself (`--answers`), as a JSON object by task id.
pub(crate) fn given_answers(path: &Path) -> Result<Map<String, Value>> {
    serde_json::from_value(json_input(path)?).context("the answers are not a JSON object")
}

pub fn submit(args: &SubmitArgs) -> Result<ExitCode> {
    let run = std::path::absolute(&args.run)
        .with_context(|| format!("resolving {}", args.run.display()))?;
    let step = crate::observed::submit(
        &run,
        "review",
        args.observed.as_deref(),
        args.resume,
        |late| {
            submit_abandoning(
                args,
                &[args.abandoned.as_slice(), late].concat(),
                &crate::filing_worker::BoundedWriter,
            )
        },
    )?;
    crate::paged::print(&step, &args.paging)
}

/// The step `submit` prints, with what its telemetry write did.
pub(crate) fn submit_step(args: &SubmitArgs) -> Result<Value> {
    submit_step_with(args, &crate::filing_worker::BoundedWriter)
}

/// [`submit_step`], its telemetry filed through `w`: a recovery's refile files through the writer
/// its stop would have been filed through.
pub(crate) fn submit_step_with(args: &SubmitArgs, w: &dyn filing::Writer) -> Result<Value> {
    submit_abandoning(args, &args.abandoned, w)
}

/// [`submit_step`] with `abandoned` the tasks abandoned at their deadline.
fn submit_abandoning(
    args: &SubmitArgs,
    abandoned: &[String],
    w: &dyn filing::Writer,
) -> Result<Value> {
    let began = Instant::now();
    let given = args.answers.as_deref().map(given_answers).transpose()?;
    let run = std::path::absolute(&args.run)
        .with_context(|| format!("resolving {}", args.run.display()))?;
    // A run started with no plugin root known, or whose own was uninstalled, files through one
    // found now, kept for every later write: a resume re-files a lost record through it.
    filing::adopt(&run, filing_root(args.record_root.as_deref()).as_deref());
    // Before anything else a resume does — even one refused below — the records of the run's
    // stopped parts that did not land are filed again; a finished run whose own record did not land
    // is filed again rather than refused.
    let earlier = if args.resume {
        filing::resuming(&run, w)
    } else {
        Vec::new()
    };
    if args.resume
        && let Some(step) = filing::refile(&run, earlier.clone(), w)
    {
        return Ok(step);
    }
    refuse_folded(&run, args)?;
    let said = step::Said {
        degraded: &args.degraded,
        limit: args.limit.as_deref(),
        resume: args.resume,
        post: None,
        abandoned,
        died: &args.died,
        host_errors: &args.host_errors,
    };
    let stepped = step::submit_with(&run, given.as_ref(), &said).map_err(|e| {
        // A refused resume still says what its re-filing of the stopped parts lost. A run an
        // earlier format wrote goes on no further, so the records it kept or lost are re-filed
        // whatever the submit asked — a resume did so above — and nothing new is filed: the
        // engine's own record of a run the binary did not finish covers its open segment. A newer
        // format's run is left to the craft that wrote it (realm @nick/craft, node #618).
        let mut lost = earlier.clone();
        if !args.resume && is_state_version_refusal(&e) {
            lost.extend(refile_kept(&run, w));
        }
        // The step's own error is kept whole, its causes with it: a resume that failed on a file
        // is told apart from one the binary refused (`crate::run::untaken`).
        let e = anyhow::Error::new(e);
        if lost.is_empty() {
            e
        } else {
            e.context(format!(
                "the step failed, and the run's telemetry: {}",
                lost.join("; ")
            ))
        }
    });
    let step = stamped(stepped?, began);
    let host = filing::Host {
        agents: args.agents,
        output_tokens: args.output_tokens,
        output_tokens_scope: args.output_tokens_scope.clone(),
        resume: args.resume,
        session: session(),
    };
    Ok(match filing::submitted(&run, &step, &host, earlier, w) {
        Some(filed) => filing::with_filing(step, filed),
        None => step,
    })
}

/// Whether `e` refuses a run whose state another format wrote.
fn is_state_version_refusal(e: &craft_review::Error) -> bool {
    matches!(
        e,
        craft_review::Error::State(craft_review::state::StateError::Version { .. })
    )
}

/// The records of `run` it kept or lost, filed again as a resume files them; what did not land.
fn refile_kept(run: &Path, w: &dyn filing::Writer) -> Vec<String> {
    let mut lost = filing::resuming(run, w);
    let refiled = filing::refile(run, Vec::new(), w);
    let said = refiled.as_ref().and_then(|s| s.pointer("/filing/lost"));
    let said = said.and_then(Value::as_array).into_iter().flatten();
    lost.extend(said.filter_map(Value::as_str).map(str::to_owned));
    lost
}

/// A stopped run that files its telemetry goes on only by `--resume`, which keeps the stopped
/// segment's record until it lands and opens a new segment; a plain submit would go on in a
/// segment whose checkpoints the stop already folded into its record.
fn refuse_folded(run: &Path, args: &SubmitArgs) -> Result<()> {
    let recording = filing::state_path(run).exists();
    let stopped = || craft_review::state::load(run).is_ok_and(|s| s.stopped.is_some());
    if recording && !args.resume && args.limit.is_none() && stopped() {
        anyhow::bail!(
            "the run in {} stopped and files its telemetry by segment: resume it with `{}`",
            run.display(),
            craft_review::stop::resume_in(run)
        );
    }
    Ok(())
}

pub fn status(args: &StatusArgs) -> Result<ExitCode> {
    if args.brief {
        return print(&status::brief(&args.run)?);
    }
    crate::paged::print(&status::status(&args.run)?, &args.paging)
}

/// Where the run in `run` stands, as `status` prints it.
pub(crate) fn status_step(run: &Path) -> Result<Value> {
    Ok(status::status(run)?)
}

/// A `--recall-degraded` text: refused when nothing but whitespace and control characters.
pub(crate) fn recall_note(s: &str) -> Result<String, String> {
    if s.chars().any(|c| !c.is_control() && !c.is_whitespace()) {
        Ok(s.to_owned())
    } else {
        Err("a blank note: say why the launcher's recall may not have read the whole store".into())
    }
}

/// The reviewer's profile's `[lenses]` section for the repository at `cwd` (realm @nick/craft, node
/// #644); `Err` why it could not be read; empty when there is no profile.
fn lenses_of(
    cwd: &std::path::Path,
) -> Result<Vec<(String, craft_review::composition::State)>, String> {
    profile_section(cwd, craft_review::project::lenses::of)
}

/// One section of the reviewer's profile of the repository at `cwd`, as `read` reads it; its
/// default when there is no home to hold a profile, or why it could not be read.
fn profile_section<T: Default, E: std::fmt::Display>(
    cwd: &std::path::Path,
    read: impl FnOnce(&std::path::Path) -> Result<T, E>,
) -> Result<T, String> {
    let Some(projects) = crate::init::projects_dir() else {
        return Ok(T::default());
    };
    let (path, _) =
        craft_review::project::profile_path(&projects, cwd).map_err(|e| e.to_string())?;
    read(&path).map_err(|e| e.to_string())
}

/// How a review's mutants run: this binary as their worker, for the budget the reviewer's profile
/// names, or the default (realm @nick/craft, node #645).
fn mutants_setup(cwd: &std::path::Path) -> Option<craft_review::gate::mutants::MutantsSetup> {
    use craft_review::project::{mutants, profile_path};
    let path = crate::init::projects_dir().map(|p| profile_path(&p, cwd));
    let (section, note) = match path {
        Some(Ok((p, _))) => match mutants::of(&p) {
            Ok(s) => (s, String::new()),
            Err(e) => (mutants::MutantsSection::default(), e.to_string()),
        },
        Some(Err(e)) => (mutants::MutantsSection::default(), e.to_string()),
        None => (mutants::MutantsSection::default(), String::new()),
    };
    Some(craft_review::gate::mutants::MutantsSetup {
        exe: std::env::current_exe().ok()?,
        budget: section.budget(craft_review::gate::mutants::BUDGET),
        off: section.off,
        cargo: "cargo".into(),
        nix: "nix".into(),
        note,
        scratch: None,
    })
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use clap::Parser;

    use super::{StartArgs, installed_copy, round_depth, run_dir_in};

    #[derive(Parser)]
    struct Cli {
        #[command(flatten)]
        start: StartArgs,
    }

    /// The depth and extra lenses of a start given `argv`.
    fn round(argv: &[&str]) -> (bool, Option<String>) {
        let cli = Cli::try_parse_from(std::iter::once("craft").chain(argv.iter().copied()));
        round_depth(&cli.unwrap().start)
    }

    #[test]
    fn a_delta_round_naming_neither_goes_light_without_the_repos_reviewers() {
        assert_eq!(round(&["--delta"]), (true, Some("off".into())));
    }

    #[test]
    fn a_named_depth_or_extra_lenses_win_on_a_delta_round() {
        assert_eq!(
            round(&["--delta", "--depth", "full"]),
            (false, Some("off".into()))
        );
        assert_eq!(
            round(&["--delta", "--extra-lenses", "reviewer"]),
            (true, Some("reviewer".into()))
        );
    }

    #[test]
    fn a_run_that_is_no_delta_keeps_its_defaults() {
        assert_eq!(round(&[]), (false, None));
        assert_eq!(round(&["--depth", "light"]), (true, None));
    }

    #[test]
    fn with_an_empty_home_the_run_dir_is_under_the_passwd_home_beside_the_store() {
        let home = craft_store::read::home_from(Some("".into()));
        let dir = run_dir_in(home.clone()).unwrap();
        assert!(dir.is_absolute(), "{}", dir.display());
        assert!(dir.starts_with(home.unwrap().join(".craft/runs/cli")));
        drop(run_dir_in(None).unwrap_err());
    }

    /// A plugin of this version installed as `name` under the config directory `config`, its files
    /// `held` beside its manifest.
    fn install(config: &Path, name: &str, held: &[&str]) -> PathBuf {
        let root = config
            .join("plugins/cache/craft")
            .join(name)
            .join(env!("CARGO_PKG_VERSION"));
        for file in [".claude-plugin/plugin.json"].iter().chain(held) {
            let at = root.join(file);
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            std::fs::write(at, "{}").unwrap();
        }
        root
    }

    const RULES: &str = "skills/review-rules/SKILL.md";

    #[test]
    fn the_installed_copy_is_under_the_config_dir_else_home_and_names_this_version() {
        let (c, h) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let config = Some(c.path().to_path_buf());
        let home = Some(h.path().to_path_buf());
        assert_eq!(installed_copy(config.clone(), home.clone()), None);
        let in_config = install(c.path(), "craft", &[RULES]);
        let in_home = install(&h.path().join(".claude"), "craft", &[RULES]);
        assert_eq!(installed_copy(config, home.clone()), Some(in_config));
        assert_eq!(installed_copy(None, home), Some(in_home));
        assert_eq!(installed_copy(None, None), None);
    }

    #[test]
    fn the_installed_copy_is_the_one_that_holds_the_review_whichever_name_it_is_under() {
        let c = tempfile::tempdir().unwrap();
        let found = || installed_copy(Some(c.path().to_path_buf()), None);
        install(
            c.path(),
            "craft-developer",
            &["skills/rust-unsafe/SKILL.md"],
        );
        install(c.path(), "craft", &[]);
        assert_eq!(found(), None, "a developer-only and an empty plugin");
        let review = install(c.path(), "craft-review", &[RULES]);
        assert_eq!(found(), Some(review.clone()));
        let old = install(c.path(), "craft", &[RULES]);
        assert_eq!(
            found(),
            Some(review.clone()),
            "the review's own comes first"
        );
        std::fs::remove_file(review.join(RULES)).unwrap();
        assert_eq!(
            found(),
            Some(old),
            "one with no review does not end the search"
        );
    }
}
