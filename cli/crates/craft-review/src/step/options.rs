//! What `start` needs, as the host or `craft review run` gives it.

use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::chain::depth::{LENSES, lens_choice};
use crate::chain::hash;
use crate::gate::GateSetup;
use crate::memory::Memory;
use crate::publish::PostSetup;
use crate::rereview;
use crate::sources::SourcesSetup;

/// What `start` needs.
#[derive(Debug, Clone, Default)]
pub struct StartOptions {
    pub cwd: PathBuf,
    pub base: Option<String>,
    pub run_dir: PathBuf,
    /// craft's checkout and plugin version, for the review-rules paths the prompts name.
    pub craft_root: Option<String>,
    pub craft_version: Option<String>,
    /// A light pass (`depth=light`): the diff-scoped lenses, one round, only Medium and above
    /// verified — and a weak assertion naming its regression, whose verifier is asked whether the
    /// change's promise is unmet (realm @nick/craft, node #619).
    pub light: bool,
    /// Start a new chain of rounds rather than build on the branch's earlier round.
    pub fresh: bool,
    /// The run reviews only the fix commits since an earlier review: a delta round, which never
    /// approves.
    pub delta: bool,
    /// Every this-many-th round of a chain reviews the whole diff again; 0, never. With 2 or more,
    /// after a finished round and with commits since its head, that re-read runs light whatever
    /// `light` asks ([`crate::rereview::Chain::lowers_depth`]); otherwise the depth asked stands.
    /// Of 2 or more, with nothing new since that round, it waits for one with something new; 1
    /// reads the whole diff every time.
    pub full_every: u32,
    /// The agent budget of the lens rounds (`--lens-agents`): a later round whose lens tasks would
    /// take the rounds past it is not bought; `None`, the first round's lens tasks plus those of
    /// them a later round may send again (realm @nick/craft, node #634).
    pub lens_agents: Option<u32>,
    /// Where earlier runs are looked for; the run directory's parent when `None`.
    pub runs: Option<PathBuf>,
    /// Strict mode: the maintainability bar is a presumption of block.
    pub strict: bool,
    /// Every lens, the reviewer's profile's composition aside: the release's full review.
    pub all_lenses: bool,
    /// The reviewer's profile's `[lenses]` section, each `profile:lens` with its state
    /// ([`crate::composition`]); empty with `lenses_unread` naming why when it could not be read.
    pub lenses: Vec<(String, crate::composition::State)>,
    pub lenses_unread: String,
    /// The reviewer's profile's allowed lenses, `[allowed]` ([`crate::composition::allow`], realm
    /// @nick/craft, node #844): `None` with no list, and with `allowed_unread` naming why when it
    /// could not be read.
    pub allowed: Option<Vec<String>>,
    pub allowed_unread: String,
    /// What the list was written from, `[allowed_from]` (realm @nick/craft, node #899): `None` when
    /// the profile does not say, and with `allowed_from_unread` naming why when it could not be
    /// read; either way the run says it cannot name the lenses craft added since.
    pub allowed_from: Option<crate::project::allowed::AllowedFrom>,
    pub allowed_from_unread: String,
    /// The reviewer's profile's `[project]` section ([`crate::project::properties`]); none set,
    /// with `project_unread` naming why, when it could not be read.
    pub project: crate::project::properties::Properties,
    pub project_unread: String,
    /// The launcher's own records (`priorDecisions`) as given, added to what the run recalls; `Err`
    /// names why the host's list could not be read, which refuses it and runs the review anyway.
    pub prior_decisions: Option<Result<Value, String>>,
    /// Recall the project's memory beside the scouts; without it only `prior_decisions` apply.
    pub recall: bool,
    /// Why the launcher's own recall may not have read the whole store (`--recall-degraded`): the
    /// run names it and reads as degraded; taken only with `recall` false.
    pub recall_degraded: Option<String>,
    /// Where the reviewer's profile and the sources cache are: the integration points' sources are
    /// prepared before the first tasks. `None`, none are.
    pub sources: Option<SourcesSetup>,
    /// How the mechanical gate runs its tools before the scouts; `None`, it does not run, and the
    /// report says so.
    pub gate: Option<GateSetup>,
    /// The launching run's gate to take rather than run one (`--gate-from`, the directory
    /// `craft review gate` wrote): its seeds on this run's files reach the lenses
    /// ([`crate::gate::alone::taken`]); over `gate` when both are given.
    pub gate_from: Option<PathBuf>,
    /// How the mutants of the change run beside the lens rounds once the Rust gate's checks passed
    /// ([`crate::gate::mutants`]); `None`, they do not, and the report says so.
    pub mutants: Option<crate::gate::mutants::MutantsSetup>,
    /// The consumer's own agents to run as extra lenses, as the host names them (`extraLenses`):
    /// names separated by commas or spaces, or `off`; `None`, discovered on a light pass and off
    /// on a full review ([`crate::extra::request`]).
    pub extra_lenses: Option<String>,
    /// The directory the host session runs in, whose project's `.claude/agents` discovery reads;
    /// the process's working directory when `None`.
    pub session: Option<PathBuf>,
    /// Unit mode (`unitScope`, off by default): each sliceable lens confined to a batch of the
    /// units its profile finds, a contract lens per touched unit and a coordinator after the rounds
    /// ([`crate::units`]).
    pub unit_scope: bool,
    /// The directory (or file) of the change to review (`path`), repository-relative or absolute
    /// inside the repository; `None`, the whole change ([`crate::scope`]).
    pub path: Option<String>,
    /// Publish the findings on the branch's PR when the run finishes (`comment`): the defects
    /// posted with the craft-finding marker, the doubtful ones listed for the reviewer
    /// ([`crate::publish`]); off, nothing is posted.
    pub comment: bool,
    /// The optional lenses to run (`optional`): `all`, or their names separated by commas or
    /// spaces; `None`, none ([`crate::optional`]).
    pub optional: Option<String>,
    /// A parent engine launched the run (`nested`): it builds on no earlier round of the branch
    /// and files no round record for a later one, as the engine keeps a nested run out of the chain.
    pub nested: bool,
    /// The pull request under review (`pr`), whose head `HEAD` must be or hold, else the run moves
    /// to craft's own worktree of that head, one per head and never moved (`worktrees`), refused
    /// only where it cannot: on a
    /// detached `HEAD` its head branch keys the round chain ([`rereview::branch`]); `None`, gh is
    /// asked for the open one whose head is `HEAD`.
    pub pr: Option<u64>,
    /// How gh is asked for that pull request; `None`, it is not asked and a detached `HEAD`
    /// chains nothing.
    pub chain_gh: Option<PostSetup>,
    /// Where craft lays its own worktree of a pull request given whose head `HEAD` does not hold
    /// (`~/.craft/worktrees`), the run then reviewing there ([`rereview::branch::checkout`]);
    /// `None`, such a run is refused.
    pub worktrees: Option<PathBuf>,
    /// The host `craft review run` drives the steps in (its backend), whose task agents run in the
    /// run's worktree itself; `None`, the Claude Code plugin's review engine drives them through
    /// `start` and `submit`, its task agents in the session's directory.
    pub runtime: Option<String>,
    /// The models that host was told to run the tasks on, as the driver names them; `None`, none
    /// were named, or the driver of the steps does not say.
    pub models: Option<String>,
    /// The command that drives the run when the binary does, for the resume lines the run names
    /// ([`crate::state::RunState::driven`]); its host binary as given, which the start roots in
    /// the repository the run's tasks start in ([`craft_step::stop::Driven::rooted`]).
    pub driven: Option<craft_step::stop::Driven>,
    /// A stop asked of the start in flight (`craft review run` on a stopping signal): the gate's
    /// tools, the sources' git and the consumers' name search stop, and the run opens with what
    /// they had, each saying it was stopped.
    pub cancel: crate::cancel::Cancel,
}

impl StartOptions {
    /// How the run asks to join its branch's chain of rounds.
    pub(super) const fn asked(&self) -> crate::rereview::Asked {
        crate::rereview::Asked {
            fresh: self.fresh,
            delta: self.delta,
            nested: self.nested,
        }
    }

    /// The memory the run starts with: the launcher's decisions, recalled as it asked.
    pub(super) fn memory(&self) -> Memory {
        Memory::open(self.prior_decisions.clone())
            .recalling(self.recall, self.recall_degraded.as_deref())
    }

    /// How the run in `cwd` is asked to read, over `profiles`, for the rounds before it to be judged
    /// by (realm @nick/craft, node #1054). Every option is named here, with no `..`: a new one does
    /// not compile until it is put in one of the three groups, so none is silently taken as read.
    pub(super) fn depth(
        &self,
        cwd: &Path,
        profiles: &[crate::profile::Profile],
    ) -> crate::chain::Depth {
        let Self {
            // Ordered: the branch's rounds must have read no less.
            light,
            strict,
            all_lenses,
            unit_scope,
            extra_lenses,
            optional,
            gate,
            gate_from,
            mutants,
            // Ordered by the commits themselves, which `rereview::unchanged` compares: how far back
            // the run reads, and whether it leaves out what a merge brought.
            base: _,
            delta: _,
            // Equal: what else decides what is read, or by what.
            lenses,
            lenses_unread,
            allowed,
            allowed_unread,
            project,
            project_unread,
            sources,
            lens_agents,
            craft_root,
            craft_version,
            runtime,
            models,
            recall,
            recall_degraded,
            // Equal too, compared apart: the records one by one (`chain::cover::given`), the path as
            // part of the chain's key.
            prior_decisions: _,
            path: _,
            // No effect on what is read of the commit the run stands on. The directories it works
            // in; `session` among them, where a light pass finds the repository's own reviewers: a
            // known limit, `docs/cli.md` names it.
            cwd: _,
            run_dir: _,
            runs: _,
            session: _,
            worktrees: _,
            // Whether there is a round to build on, and which.
            fresh: _,
            full_every: _,
            nested: _,
            pr: _,
            chain_gh: _,
            // What the report says beside the reading.
            allowed_from: _,
            allowed_from_unread: _,
            // Publishing, resuming and stopping.
            comment: _,
            driven: _,
            cancel: _,
        } = self;
        // A gate handed on from the launching run has no mutants of its own, nor any other host
        // than a Unix one.
        let own_gate = gate.is_some() && gate_from.is_none();
        let mutants = mutants
            .as_ref()
            .filter(|m| cfg!(unix) && own_gate && !m.off);
        let (points, graph, graph_there) = profiled(cwd, sources.as_ref());
        let same = [
            (
                LENSES,
                hash(&(
                    lens_choice(lenses, allowed.as_deref()),
                    lenses_unread,
                    allowed_unread,
                )),
            ),
            (
                "with other project properties in the reviewer's profile",
                hash(&(project, project_unread)),
            ),
            (
                "with other integration points in the reviewer's profile",
                points,
            ),
            ("with another code graph", graph),
            (
                "on another agent budget of the lens rounds (`--lens-agents`)",
                hash(lens_agents),
            ),
            (
                "with another version or copy of craft",
                hash(&(env!("CARGO_PKG_VERSION"), craft_version, craft_root)),
            ),
            ("on another host", hash(runtime)),
            ("on other models", hash(models)),
            (
                "with another recall of the project's memory (`--no-recall`, `--recall-degraded`)",
                hash(&(recall, recall_degraded.is_some())),
            ),
        ];
        crate::chain::Depth {
            light: *light,
            strict: *strict,
            all_lenses: *all_lenses,
            unit_scope: *unit_scope,
            extra: crate::extra::request(extra_lenses.as_deref(), *light).agents,
            optional: crate::optional::request(optional.as_deref(), profiles).0,
            gate: gate.is_some() || gate_from.is_some(),
            mutants: mutants.map_or(0, |m| m.budget.as_secs()),
            sources: true,
            graph: graph_there,
            resumed: false,
            same: same.map(|(how, by)| (how.to_owned(), by)).into(),
        }
    }

    /// Where earlier runs are looked for: `runs`, else the run directory's parent.
    pub(super) fn runs_or_parent(&self) -> Option<PathBuf> {
        self.runs
            .clone()
            .or_else(|| self.run_dir.parent().map(Path::to_path_buf))
    }

    /// How the run in `dir` asks gh for the pull request a detached `HEAD` heads, its output kept
    /// in `dir/chain`.
    pub(super) fn chain_lookup(&self, dir: &Path) -> rereview::branch::Lookup<'_> {
        rereview::branch::Lookup {
            pr: self.pr,
            gh: self.chain_gh.as_ref(),
            dir: dir.join("chain"),
        }
    }
}

/// The digests of the integration points and of the code graph a run in `cwd` finds through
/// `sources`, and whether there is a graph for it to ask: one the profile records as answering, or,
/// when it records none, the program a review looks for then, there to be run.
fn profiled(cwd: &Path, sources: Option<&SourcesSetup>) -> (String, String, bool) {
    let profile = sources.map(|s| crate::sources::profile(cwd, s));
    let profile = profile.as_ref().map(|p| p.as_ref().map(Option::as_ref));
    let points = profile.map(|p| p.map(|p| p.map_or(&[][..], |p| &p.integrations)));
    let graph = profile.map(|p| p.map(|p| p.and_then(|p| p.code_graph.as_ref())));
    let there = match graph {
        Some(Ok(Some(g))) => g.asked(),
        Some(Ok(None)) => sources.is_some_and(|s| crate::consumers::there(&s.code_graph)),
        Some(Err(_)) | None => false,
    };
    let cached = sources.map(|s| s.cache.is_ok());
    let graph = hash(&(graph, sources.map(|s| &s.code_graph)));
    (hash(&(points, cached)), graph, there)
}

#[cfg(test)]
mod tests;
