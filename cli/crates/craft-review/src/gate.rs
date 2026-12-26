//! The mechanical gate before the lenses (the `Gate` phase of `integrations/shared/review-profile.mjs`; the tool
//! distinction of realm @nick/craft, node #238): per language profile, the binary runs the tools
//! itself — clippy and semgrep for Rust; `nix flake check`, statix and deadnix for Nix — each
//! bounded by one time budget, as stage 5 runs git: the changed packages of one workspace in one
//! clippy run per pass, semgrep beside the clippy runs, and a tool the budget never let start named
//! so (realm @nick/craft, node #898). The engine hands this to an agent only because
//! its sandbox spawns no process; reading a project's own lint recipe, which takes judgement, is
//! the reviewer's at `craft init`, not the gate's. CI is read only when the gate's own build is
//! impossible (cargo or cargo-clippy missing or unstartable, dev shell could not enter, toolchain
//! mismatch, or cargo ended with no compiler error — never on timeout, spent budget, or
//! cancellation), and it informs, never certifies (`gate/ci.rs`, realm @nick/craft, nodes #482,
//! #487): a red check the reviewer's CI map names for the head blocks; a green one is reported and
//! the signal stays unknown, as it does without a map, gh or network.
//! A red check this change is answerable for blocks the review before any lens; a clippy, statix
//! or deadnix diagnostic on a line the change added, and any result of semgrep's repository rules
//! in a changed file, is a seed finding every lens and verifier sees, carrying its `toolRule`; a
//! tool that is not installed is named, and the review goes on. A seed tool the gate asked for
//! and that did not answer — not installed, past the budget, broken, or printing what is not JSON
//! — leaves its track unknown, and the verdict line names it and why (realm @nick/craft, node
//! #743).
//! clippy and `nix flake check` build and run the branch's code (build scripts, proc macros,
//! flake checks, and the flake dev shell's `shellHook` when clippy runs inside it): a run started
//! with `--no-gate` runs none of them, and says so.

use std::ffi::OsString;
use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::coverage::Exit;

pub mod alone;
#[cfg(test)]
#[cfg(unix)]
mod budget_tests;
mod cause;
mod check;
mod ci;
#[cfg(test)]
mod ci_expr_tests;
#[cfg(test)]
mod ci_inform_tests;
#[cfg(test)]
#[cfg(unix)]
mod ci_missing_tests;
mod ci_read;
#[cfg(test)]
mod ci_read_tests;
#[cfg(test)]
mod ci_reusable_tests;
#[cfg(test)]
mod ci_tests;
mod ci_verdict;
#[cfg(test)]
mod ci_world;
mod clippy;
mod devshell;
#[cfg(test)]
mod devshell_tests;
mod devshell_toolchain;
#[cfg(test)]
mod devshell_toolchain_tests;
#[cfg(test)]
#[cfg(unix)]
mod hang_tests;
pub(crate) mod lines;
mod lock;
#[cfg(test)]
mod locked_tests;
pub mod mutants;
mod nix;
mod nix_answer;
#[cfg(test)]
mod nix_bare_tests;
#[cfg(test)]
mod nix_broken_tests;
mod nix_fault;
mod nix_lint;
#[cfg(test)]
mod nix_provenance_tests;
#[cfg(test)]
mod nix_tests;
#[cfg(test)]
mod nothing_tests;
pub(crate) mod runner;
mod rust;
mod section;
mod semgrep;
#[cfg(test)]
#[cfg(unix)]
mod semgrep_env_tests;
#[cfg(test)]
#[cfg(unix)]
mod since_tests;
#[cfg(test)]
pub(crate) mod tests;
#[cfg(test)]
#[cfg(unix)]
mod tool_scan_tests;
#[cfg(test)]
pub(crate) mod unanswered_tests;
#[cfg(test)]
#[cfg(unix)]
mod unfinished_tests;
pub mod unknown;
#[cfg(test)]
#[cfg(unix)]
mod unread_tests;
mod whole;
mod whole_rust;
#[cfg(test)]
mod whole_rust_bound_tests;
#[cfg(test)]
mod whole_rust_cap_tests;
#[cfg(test)]
mod whole_rust_linted_tests;
#[cfg(test)]
mod whole_rust_meta_tests;
#[cfg(test)]
mod whole_rust_roots_tests;
#[cfg(test)]
mod whole_rust_tests;
#[cfg(test)]
mod whole_rust_windows_tests;
#[cfg(test)]
mod whole_tests;
mod workspaces;
#[cfg(test)]
mod workspaces_tests;
#[cfg(test)]
mod workspaces_two_tests;

use check::{Acc, Cx, Over};
pub use section::section;
pub use whole::run_whole;

/// How long the whole gate may run: with the sources' 240 s beside it, well under the 600 s the
/// driver gives `review start` (`integrations/shared/cli-review-steps.mjs`).
const BUDGET: Duration = Duration::from_secs(300);

/// How a run's gate is run.
#[derive(Debug, Clone)]
pub struct GateSetup {
    /// How long the whole gate may run.
    pub budget: Duration,
    /// The PATH its tools are looked up on, when not craft's own.
    pub path: Option<OsString>,
    /// The directory the run reviews (`path`, repository-relative): when it is a Cargo package or
    /// inside one, clippy lints that package alone (`-p`), so per-crate runs of one workspace do
    /// not lint the same packages side by side.
    pub scope: Option<String>,
    /// Where the reviewers' profiles are (`~/.craft/projects`): the CI map is read from the
    /// repository's when the gate cannot build the head itself. `None`, CI is not read.
    pub projects: Option<std::path::PathBuf>,
    /// Whether the run reviews craft's own worktree of a pull request (realm `@nick/craft`, node
    /// #517), shared by every run on its head: there the gate writes no tracked file — clippy runs
    /// with `--locked` where a lockfile is — so no run leaves it dirty for the next. In the
    /// user's own checkout, `false`: the gate builds as it always did.
    pub locked: bool,
    /// A stop asked of the run: the tool running is killed with its group and no other starts, the
    /// gate then ending with what it had.
    pub cancel: crate::cancel::Cancel,
}

impl Default for GateSetup {
    fn default() -> Self {
        Self {
            budget: BUDGET,
            path: None,
            scope: None,
            projects: None,
            locked: false,
            cancel: crate::cancel::Cancel::default(),
        }
    }
}

/// Whether a profile's gate passed, failed, could not be established, or had nothing to establish
/// — changed `.rs` files no Cargo package holds, or a Nix change with no `flake.nix` whose linters
/// ran clean: nothing to gate is no unknown signal and caps no verdict (realm @nick/craft, node
/// #487).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Pass,
    Fail,
    #[default]
    Unknown,
    Nothing,
}

/// One raw diagnostic a deterministic gate tool reported on a scanned file, captured before
/// `cx.lines.touches` line filtering so a re-review never retires a prior still present on an
/// untouched line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolDiag {
    pub file: String,
    pub rule: String,
    pub title: String,
}

/// One run of a deterministic gate tool: the `files` it scanned cleanly to completion, and every raw
/// diagnostic it reported on them before line filtering, clippy's on any other changed file too,
/// since a package's run may report on another package's file. One with neither rule nor title is a
/// diagnostic the gate could not place, which may be at that file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolScan {
    pub tool: String,
    pub files: Vec<String>,
    pub findings: Vec<ToolDiag>,
}

/// One profile's gate as it came out.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Track {
    pub profile: String,
    pub status: Status,
    /// What ran and how each came out, one line: what a verifier re-runs a tool's finding by.
    pub provenance: String,
    /// The red checks this change is answerable for: any blocks the review.
    pub failed_checks: Vec<String>,
    /// The tools not installed, each skipped.
    pub missing: Vec<String>,
    pub notes: Vec<String>,
    /// Each seed tool this profile's gate asked for and that did not answer, with why (realm
    /// @nick/craft, node #743): what the verdict line names. Kept whatever the status came to.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub unanswered: Vec<String>,
    /// Whether its primary checks passed, read before the seed tools: the change's tests are then
    /// known to build, whatever a seed tool that did not answer made of the status, so the mutants
    /// still run ([`mutants`]; realm @nick/craft, node #743). Optional, so a track written before
    /// it reads as not passed.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub checks_passed: bool,
    /// How many seed findings it gave the lenses.
    pub seeds: usize,
    /// Whether its cargo ran inside the checkout's flake dev shell: the mutants run where it did
    /// ([`mutants`]). Optional, so a track written before it reads as outside.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub dev_shell: bool,
    /// Deterministic gate tool scans that ran cleanly to completion on specific files, carrying
    /// every raw diagnostic reported on those files before line filtering. Absent in older states
    /// and `gate-result.json`, deserializing to empty (fail-closed: retires nothing).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tool_scans: Vec<ToolScan>,
    /// The tools of `tool_scans` a run of which was due on this profile's change and did not finish
    /// clean, or did not start: such a run may be the one that reports on a file another run
    /// scanned, so none of the tool's scans vouches for its file. clippy's two passes alone, the
    /// only tools run more than once over files each other's runs may report on; a whole scope's
    /// gate, by which nothing is retired, does not name the packages it gives no run here. Absent
    /// in older states, which hold no scan to retire by.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unfinished: Vec<String>,
}

/// A run's gate: each profile's that has one, in the tracks' order. Optional, so a state written
/// before it reads as a run without one.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Gate {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tracks: Vec<Track>,
    /// Why no gate ran at all, when none did.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub skipped: String,
    /// The directory of the launching run's gate this run took rather than running its own
    /// (`--gate-from`, [`alone::taken`]); empty when the run gated itself or not at all.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub from: String,
    /// Why the change's lines could not be read (git's zero-context diff failed, as on a changed
    /// path that is not UTF-8): no tool diagnostic was matched to a changed line, so none of those
    /// reached the lenses as a seed. Said in the section and as a degraded note, never silent;
    /// empty when they were read.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub unread_lines: String,
    /// The mutants of the change, while they run beside the lens rounds ([`mutants`]); none when
    /// none were launched.
    #[serde(skip_serializing_if = "mutants::Mutants::says_nothing")]
    pub mutants: mutants::Mutants,
    /// Whether it judged a whole scope rather than a change ([`run_whole`]): what its report and
    /// exit say of what it did not do. Optional, so a review's gate reads as one of a change.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub whole: bool,
}

impl Track {
    /// Whether the change's tests are known to build, so the mutants may run on them: a track that
    /// passed, or one left unknown after its primary checks passed — by a seed tool that did not
    /// answer (realm @nick/craft, node #743), or by packages past the cap of a change's clippy runs
    /// (#930), whose mutants, where they hold any, run only after their own baseline builds the
    /// package's unit tests. Red, not run, nothing to check, or a build that did not happen: no.
    #[must_use]
    pub fn tests_build(&self) -> bool {
        match self.status {
            Status::Pass => true,
            Status::Unknown => self.checks_passed,
            Status::Fail | Status::Nothing => false,
        }
    }
}

impl Gate {
    /// A run started without a gate (`--no-gate`).
    #[must_use]
    pub fn not_asked() -> Self {
        Self {
            tracks: Vec::new(),
            skipped:
                "skipped on request (`--no-gate`): no tool built, linted or ran the branch's code"
                    .into(),
            from: String::new(),
            unread_lines: String::new(),
            mutants: mutants::Mutants::default(),
            whole: false,
        }
    }

    /// An audit of a whole scope started without a gate (`--no-gate`).
    #[must_use]
    pub fn not_asked_whole() -> Self {
        Self {
            skipped:
                "skipped on request (`--no-gate`): no tool built, linted or ran the project's code"
                    .into(),
            whole: true,
            ..Self::not_asked()
        }
    }

    /// What the gate's unread changed lines cost, as the section and the degraded notes say it;
    /// `None` when they were read.
    #[must_use]
    pub fn unread_note(&self) -> Option<String> {
        (!self.unread_lines.is_empty()).then(|| {
            format!(
                "the gate could not read the change's lines ({}): no clippy, statix or deadnix diagnostic was matched to a changed line, so none reached the lenses as a seed — semgrep's results, matched by file, still did",
                self.unread_lines
            )
        })
    }

    /// Whether it answered, red or green, for every part of the change it has a gate for: not one
    /// skipped, nor one a track of which came out unknown.
    #[must_use]
    pub fn answered(&self) -> bool {
        self.skipped.is_empty() && self.tracks.iter().all(|t| t.status != Status::Unknown)
    }

    /// The provenance a verifier of `profile`'s finding is told, '' when its profile had no gate.
    #[must_use]
    pub fn provenance(&self, profile: &str) -> &str {
        self.tracks
            .iter()
            .find(|t| t.profile == profile)
            .map_or("", |t| t.provenance.as_str())
    }

    /// The exit a red gate takes before any lens: Block, as `gateFailedExit` words it.
    #[must_use]
    pub fn exit(&self) -> Option<Exit> {
        let red: Vec<&str> = self
            .tracks
            .iter()
            .filter(|t| t.status == Status::Fail)
            .map(|t| t.profile.as_str())
            .collect();
        let then = if self.whole {
            "Fix the gate and start a new audit: no lens ran over it."
        } else {
            "Fix the gate before a semantic review is worthwhile."
        };
        (!red.is_empty()).then(|| Exit {
            verdict: "Block".into(),
            line: format!(
                "⛔ Block — mechanical gate is red ({}). {then}",
                red.join(", ")
            ),
            not_run: None,
            listed: None,
        })
    }
}

/// Whether the profile `id` has a gate.
#[must_use]
pub fn gated_profile(id: &str) -> bool {
    matches!(id, "rust" | "nix")
}

/// The tracks of `tracks` whose profile has a gate, in their order.
fn gated(tracks: &[crate::state::Track]) -> Vec<&crate::state::Track> {
    tracks
        .iter()
        .filter(|t| gated_profile(&t.profile))
        .collect()
}

/// The gate of each track of `tracks` whose profile has one, over the change in `cwd` since
/// `since`; the tools' output kept under `dir`. Returns it and its seed findings, each pooled as a
/// round-0 finding of its profile.
#[must_use]
pub fn run(
    cwd: &Path,
    since: crate::git::Since<'_>,
    tracks: &[crate::state::Track],
    setup: &GateSetup,
    dir: &Path,
) -> (Gate, Vec<Value>) {
    let gated = gated(tracks);
    if gated.is_empty() {
        return (Gate::default(), Vec::new());
    }
    let (lines, unread_lines) = match crate::git::zero_context_diff(cwd, since) {
        Ok(d) => (lines::Lines::parse(&d), String::new()),
        Err(e) => (lines::Lines::default(), e.to_string()),
    };
    over(
        cwd,
        (&gated, Over::Change),
        (&lines, unread_lines),
        setup,
        dir,
    )
}

/// The gate of each of `gated` over `lines`, the lines counted as changed (`unread_lines` why
/// none could be read, '' when they were): what [`run`] and [`whole::run_whole`] share.
fn over(
    cwd: &Path,
    (gated, judged): (&[&crate::state::Track], Over),
    (lines, unread_lines): (&lines::Lines, String),
    setup: &GateSetup,
    dir: &Path,
) -> (Gate, Vec<Value>) {
    let top = crate::git::toplevel(cwd).unwrap_or_else(|_| cwd.to_owned());
    let runner = runner::Runner::new(setup.budget, setup.path.clone(), dir.join("gate"))
        .stopped_by(setup.cancel.clone());
    let mut gate = Gate {
        unread_lines,
        whole: judged != Over::Change,
        ..Gate::default()
    };
    let mut seeds = Vec::new();
    for t in gated {
        let cx = Cx {
            runner: &runner,
            top: &top,
            files: &t.files,
            lines,
            profile: &t.profile,
            scope: setup.scope.as_deref(),
            projects: setup.projects.as_deref(),
            locked: setup.locked,
            over: judged,
        };
        let mut acc = Acc::default();
        if t.profile == "rust" {
            rust::gate(&cx, &mut acc);
        } else {
            nix::gate(&cx, &mut acc);
        }
        let (track, found) = acc.into_track(&t.profile);
        gate.tracks.push(track);
        seeds.extend(found);
    }
    (gate, seeds)
}
