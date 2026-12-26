//! What one profile's gate gathers as its tools run: the checks' outcomes, the tools missing, the
//! notes, and the seed findings, each a finding as `finding-item.schema.json` shapes it with its
//! tool as `source` and the tool's own rule as `toolRule`.

use std::path::Path;

use serde_json::{Value, json};

use super::lines::Lines;
use super::runner::{Ran, Runner};
use super::{Status, ToolScan, Track};

/// What the gate judges: a change, whose added lines alone are its own, or a whole scope, every
/// line of it counted as changed ([`super::run_whole`]); `project` when that scope is the whole
/// project, none of its paths given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Over {
    Change,
    Whole { project: bool },
}

/// What a profile's tools run over.
pub(super) struct Cx<'a> {
    pub runner: &'a Runner,
    /// The working tree's top level, where every path is relative to.
    pub top: &'a Path,
    /// The changed files the profile takes.
    pub files: &'a [String],
    pub lines: &'a Lines,
    pub profile: &'a str,
    /// The directory the run reviews, repository-relative; `None`, the whole change.
    pub scope: Option<&'a str>,
    /// Where the reviewers' profiles are, for the CI map; `None`, CI is not read.
    pub projects: Option<&'a Path>,
    /// Whether the gate may write no tracked file ([`super::GateSetup::locked`]).
    pub locked: bool,
    pub over: Over,
}

impl Cx<'_> {
    /// How the files the profile takes are named: those the change touched, or those audited.
    pub(super) const fn files_are(&self) -> &'static str {
        match self.over {
            Over::Change => "changed",
            Over::Whole { .. } => "audited",
        }
    }

    /// Normalizes a tool-reported path to a `/`-separated repo-relative string: replaces `\` with
    /// `/`, strips `self.top` when absolute, and strips a leading `./`.
    fn normalize_rel(&self, path: &str) -> String {
        let top = self.top.display().to_string().replace('\\', "/");
        let top = top.trim_end_matches('/');
        let norm = path.replace('\\', "/");
        let rel = norm
            .strip_prefix(top)
            .and_then(|rest| rest.strip_prefix('/'))
            .unwrap_or(&norm);
        rel.strip_prefix("./").unwrap_or(rel).to_owned()
    }

    /// The changed file at the exact repo-relative (or absolute under `self.top`) `path`,
    /// normalized to `/` separators; `None` for any other file.
    pub(super) fn exact_changed(&self, path: &str) -> Option<&str> {
        let rel = self.normalize_rel(path);
        self.files
            .iter()
            .find(|f| f.as_str() == rel)
            .map(String::as_str)
    }

    /// The changed file a tool's path names: exact match first, then one ending in `/{rel}` (a
    /// tool reporting from a workspace below the top level); `None` for another file.
    pub(super) fn changed(&self, path: &str) -> Option<&str> {
        self.exact_changed(path).or_else(|| {
            let rel = self.normalize_rel(path);
            self.files
                .iter()
                .find(|f| f.ends_with(&format!("/{rel}")))
                .map(String::as_str)
        })
    }

    /// The changed files of this profile that end in `suffix` and are still on disk.
    pub(super) fn present(&self, suffix: &str) -> Vec<&str> {
        self.files
            .iter()
            .filter(|f| f.ends_with(suffix) && self.top.join(f).is_file())
            .map(String::as_str)
            .collect()
    }
}

/// One seed finding a tool reported.
pub(super) struct Seed<'a> {
    pub tool: &'a str,
    pub rule: &'a str,
    pub severity: &'a str,
    /// The tool's own message, verbatim.
    pub title: &'a str,
    pub file: &'a str,
    pub line: u32,
    pub rule_id: &'a str,
}

/// What a profile's gate gathered.
#[derive(Debug, Default)]
pub(super) struct Acc {
    /// The primary check's outcome; `Unknown` until one ran.
    pub status: Option<Status>,
    pub parts: Vec<String>,
    pub failed: Vec<String>,
    pub missing: Vec<String>,
    pub notes: Vec<String>,
    /// Each seed tool that did not answer, with why (realm @nick/craft, node #743).
    pub unanswered: Vec<String>,
    /// The primary checks passed, read before the seed tools: the tests the mutants run are then
    /// known to build, whatever a seed tool that did not answer went on to make of the status
    /// (realm @nick/craft, node #743).
    pub checks_passed: bool,
    pub seeds: Vec<Value>,
    /// A local build could not run: cargo or cargo-clippy is missing or unstartable (not timed
    /// out, budget-exhausted, or cancelled), the flake's dev shell did not enter, cargo hit a
    /// toolchain mismatch (`E0514`), or cargo exited non-zero with no compiler error — so the
    /// signal is unknown and CI may stand for it. Never set on timeout, spent budget, or
    /// cancellation.
    pub unbuilt: bool,
    /// cargo ran inside the flake's dev shell.
    pub dev_shell: bool,
    /// The manifest of each package a clippy run selected and that finished clean, repository-
    /// relative: what a whole scope's gate checks every package it took was linted by
    /// ([`super::whole_rust`]).
    pub linted: Vec<String>,
    /// Clean deterministic tool scans over repo-relative files with raw pre-line-filter diagnostics.
    pub tool_scans: Vec<ToolScan>,
    /// The clippy passes a due run of which did not finish clean ([`super::Track::unfinished`]).
    pub unfinished: Vec<String>,
}

impl Acc {
    /// Folds one primary check's outcome in: any fail fails it, any unknown leaves it unknown
    /// unless it failed, any pass passes the rest, and it has nothing to gate only when no check
    /// had anything.
    pub(super) fn check(&mut self, s: Status) {
        self.status = Some(match (self.status, s) {
            (Some(Status::Fail), _) | (_, Status::Fail) => Status::Fail,
            (Some(Status::Unknown), _) | (_, Status::Unknown) => Status::Unknown,
            (Some(Status::Pass), _) | (_, Status::Pass) => Status::Pass,
            (Some(Status::Nothing) | None, Status::Nothing) => Status::Nothing,
        });
    }

    /// The output of a tool that exited, or `None` with what came of it noted under `label`.
    pub(super) fn exited(
        &mut self,
        label: &str,
        tool: &str,
        ran: Ran,
    ) -> Option<(bool, String, String)> {
        match ran {
            Ran::Exited { ok, out, err, .. } => return Some((ok, out, err)),
            Ran::Missing => self.missing(label, tool),
            Ran::TimedOut(d) => {
                self.parts.push(format!("{label}: timed out"));
                self.notes.push(format!("{label} hit the gate's time budget after {}s — its signal is unknown, not a failure", d.as_secs()));
            }
            Ran::NotStarted(why) => {
                self.parts.push(format!("{label}: not started"));
                self.notes.push(format!(
                    "{label} did not start: {why} — its signal is unknown, not a failure"
                ));
            }
            Ran::Broken(e) => {
                self.parts.push(format!("{label}: could not run"));
                self.notes.push(format!("{label} could not run: {e}"));
            }
        }
        None
    }

    /// [`Self::exited`] for a seed tool the gate asked for (realm @nick/craft, node #743): one
    /// that did not answer leaves the signal unknown — never a pass — and is kept with why for the
    /// verdict line. Not installed gets a note of its own; the other outcomes already wrote theirs.
    pub(super) fn seed_tool(
        &mut self,
        label: &str,
        tool: &str,
        ran: Ran,
    ) -> Option<(bool, String, String)> {
        let missing = ran == Ran::Missing;
        let why = Self::not_answered(&ran);
        let out = self.exited(label, tool, ran);
        let Some(why) = why else {
            return out;
        };
        if missing {
            self.notes
                .push(format!("{tool} {why} — its signal is unknown, not a pass"));
        }
        self.no_answer(tool, &why);
        None
    }

    /// Why a tool that did not exit gave no answer; `None` when it exited.
    fn not_answered(ran: &Ran) -> Option<String> {
        match ran {
            Ran::Exited { .. } => None,
            Ran::Missing => Some("is not installed".to_owned()),
            Ran::TimedOut(d) => Some(format!("hit the gate's time budget after {}s", d.as_secs())),
            Ran::NotStarted(why) => Some(format!("did not start: {why}")),
            Ran::Broken(e) => Some(format!("could not run: {e}")),
        }
    }

    /// Keeps `tool` as not answered for `why` (realm @nick/craft, node #743): the track's signal
    /// is unknown, whatever the other tools said that was not a failure.
    pub(super) fn no_answer(&mut self, tool: &str, why: &str) {
        self.check(Status::Unknown);
        self.unanswered.push(format!("{tool} {why}"));
    }

    /// Names `tool` as not installed: `label` skipped, never a failure.
    pub(super) fn missing(&mut self, label: &str, tool: &str) {
        self.parts.push(format!("{label}: not installed"));
        if !self.missing.iter().any(|m| m == tool) {
            self.missing.push(tool.to_owned());
        }
    }

    /// Adds a seed unless one of the same tool rule, or the same title where none is named, is
    /// already at its place.
    pub(super) fn seed(&mut self, cx: &Cx<'_>, s: &Seed<'_>) {
        let at = |f: &Value, k: &str| f.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
        let same = self.seeds.iter().any(|f| {
            at(f, "file") == s.file
                && f.get("line") == Some(&json!(s.line))
                && (at(f, "toolRule") == s.rule
                    && (!s.rule.is_empty() || at(f, "title") == s.title))
        });
        if same {
            return;
        }
        let rule = if s.rule.is_empty() {
            String::new()
        } else {
            format!(" ({})", s.rule)
        };
        let mut f = json!({
            "severity": s.severity, "title": s.title, "file": s.file, "line": s.line,
            "why": format!("{} reports it{rule} on a line this change added or rewrote: the tool's own diagnostic, seeded by the gate.", s.tool),
            "fix": "", "blastRadius": "", "source": s.tool, "ruleId": s.rule_id, "whereChecked": "",
            "profile": cx.profile, "foundInRound": 0,
        });
        if let (false, Some(o)) = (s.rule.is_empty(), f.as_object_mut()) {
            o.insert("toolRule".into(), json!(s.rule));
        }
        self.seeds.push(f);
    }

    /// Folds in what a seed tool run beside the checks gathered in an `Acc` of its own: its
    /// outcome, provenance, notes, what was not installed or did not answer, and its seeds.
    pub(super) fn fold(&mut self, beside: Self) {
        if let Some(s) = beside.status {
            self.check(s);
        }
        self.parts.extend(beside.parts);
        for m in beside.missing {
            if !self.missing.contains(&m) {
                self.missing.push(m);
            }
        }
        self.notes.extend(beside.notes);
        self.unanswered.extend(beside.unanswered);
        self.seeds.extend(beside.seeds);
        self.tool_scans.extend(beside.tool_scans);
    }

    /// Keeps that a due run of `tool` did not finish clean ([`Self::unfinished`]).
    pub(super) fn left_unfinished(&mut self, tool: &str) {
        if !self.unfinished.iter().any(|t| t == tool) {
            self.unfinished.push(tool.to_owned());
        }
    }

    /// The track it came to and its seeds.
    pub(super) fn into_track(self, profile: &str) -> (Track, Vec<Value>) {
        let track = Track {
            profile: profile.to_owned(),
            status: self.status.unwrap_or_default(),
            provenance: self.parts.join(" · "),
            failed_checks: self.failed,
            missing: self.missing,
            notes: self.notes,
            unanswered: self.unanswered,
            checks_passed: self.checks_passed,
            seeds: self.seeds.len(),
            dev_shell: self.dev_shell,
            tool_scans: self.tool_scans,
            unfinished: self.unfinished,
        };
        (track, self.seeds)
    }
}

/// The last non-empty line of a tool's stderr, cut to one line of a note.
pub(super) fn last_line(err: &str) -> String {
    let line = err.lines().map(str::trim).rfind(|l| !l.is_empty());
    line.unwrap_or("no message").chars().take(200).collect()
}
