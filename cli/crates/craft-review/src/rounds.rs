//! The lens rounds (`lensRoundsPhase` in `integrations/shared/review-lens-rounds.mjs`): every
//! planned lens over its profile's part of the diff in the first round, then, round after round,
//! only the dispatches whose last answer found something new (realm @nick/craft, node #625), each
//! told what the pool already holds, until a round adds nothing new to the profile, no lens that
//! found something may run again within its own round limit (#632), the profile's plan's rounds
//! are spent, or the next round would take the rounds past their agent budget (#634). The
//! profiles of a run share each round and the pool. A finding is new when no pooled finding has
//! its key (file, line and title); a lens dispatch that dies, in any round, is a hole the verdict
//! reads as INCOMPLETE.
//!
//! The dispatches different profiles make of one lens over one part of the change are one task, one
//! check ([`merge`]; realm @nick/craft, node #845).

use craft_store::js::JsStr;
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::agent::Model;
use crate::content::{self, ContentError};
use crate::harm::raise::{claim_count, group_claims};
use crate::narrow::{self, Narrow, Start};
use crate::plan::Plan;
use crate::profile::Profile;
use crate::prompts::{self, LensIn, PromptContext};
use crate::state::{RunState, Task, TaskKind, TaskState};
use crate::units::Slice;

/// What one round dispatched and what it added, as `lensRounds` records it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoundYield {
    pub round: u32,
    pub agents: usize,
    pub returned: usize,
    pub new_findings: usize,
    /// Every finding the round's answers held, exact copies of pooled ones included; `None` in a
    /// state written before it was counted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw: Option<usize>,
}

/// The pool the rounds fill and the ledger of their dispatches.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rounds {
    /// The round under way, 0 before the first.
    pub round: u32,
    /// Every finding found so far, each once, its `source` the lens dispatched, its `profile` that
    /// lens's profile and its `foundInRound` the round that first found it.
    pub pool: Vec<Value>,
    pub yields: Vec<RoundYield>,
    /// The lenses dispatched, and those that answered at least once, each as `profile:lens`.
    pub expected: Vec<String>,
    pub returned: Vec<String>,
    /// Why each lens's last dispatch gave no answer, by `profile:lens`.
    pub failures: BTreeMap<String, String>,
    /// The CONSUMERS lines (`file:line`) some lens shown them marked.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub consumers_marked: Vec<String>,
    /// The CONSUMERS lines a taken lens answer left unmarked (realm @nick/craft, node #531).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub consumers_left: Vec<String>,
    /// The CONSUMERS lines some lens task's prompt showed, answered or not.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub consumers_shown: Vec<String>,
    /// The CONSUMERS lines shown to a lens task that did not answer: died, failed or still out.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub consumers_unanswered: Vec<String>,
    /// The dispatches of the last round, each as `profile:lens` with its slice's key, whose answer
    /// held a Medium or higher finding the pool lacked when the round began: the next round sends
    /// them again ([`rerun`]; realm @nick/craft, node #625); `None` before the first round's
    /// answers, and in a state written before it was kept, which reruns every lens.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rerun: Option<Vec<String>>,
    /// The lens tasks the rounds dispatched so far, and the first round's a later round may send
    /// again, which the default agent budget is counted from ([`budget`]; realm @nick/craft, node #634). Zero in a
    /// state written before they were kept, which no budget then stops.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub sent: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub first: u32,
    /// The default budget the first round set: its lens tasks, and as many again as those of them
    /// a later round may send again ([`budget`]); zero until then.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub auto: u32,
    /// The launcher's own agent budget for the lens rounds (`--lens-agents`); `None`, the default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget: Option<u32>,
    /// The dispatches that need not read the whole range, as an incomplete round before finished
    /// them ([`crate::narrow`]; realm @nick/craft, node #1058); none in a state written before it.
    #[serde(default, skip_serializing_if = "Narrow::is_empty")]
    pub(crate) narrow: Narrow,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's skip_serializing_if passes a reference"
)]
const fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// The exact key of a finding: its file and title folded, and its line, as `key` in
/// `integrations/shared/review-run.mjs`.
#[must_use]
pub fn key(f: &Value) -> String {
    let s = |k: &str| {
        f.get(k)
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_lowercase()
    };
    let line = f.get("line").and_then(Value::as_i64).unwrap_or(0);
    let title = s("title")
        .js_split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    format!("{}:{line}:{title}", s("file"))
}

/// What parts a sliced dispatch's key from its slice's, as `dispatchKey` in
/// `integrations/shared/review-lens-dispatch.mjs`: each slice of a lens is a dispatch of its own, and one that
/// never returned is a hole whatever its siblings did.
const SLICE_SEP: &str = " :: ";

/// A lens as the rounds key it: its profile and its id.
fn lens_key(profile: &str, lens: &str) -> String {
    format!("{profile}:{lens}")
}

/// One planned dispatch of a lens: of `profile`'s `plan`, over what it reads of its part (`own`), or
/// over the `i`-th of its slices.
#[derive(Debug, Clone)]
pub(crate) struct Dispatch<'a> {
    pub profile: &'a Profile,
    pub plan: &'a Plan,
    pub lens: &'a str,
    pub own: Vec<String>,
    pub slice: Option<(usize, Slice)>,
    /// Where it starts when later than the round's range ([`Narrow::cut`]).
    pub start: Option<Start>,
}

impl Dispatch<'_> {
    /// What the rounds know it by.
    pub fn key(&self) -> String {
        let slice = self.slice.as_ref().map(|(_, s)| s.key.as_str());
        key_of(&self.profile.id, self.lens, slice)
    }

    /// The files it judges: its slice's, else its part's.
    pub fn files(&self) -> &[String] {
        self.slice.as_ref().map_or(&self.own, |(_, s)| &s.files)
    }

    /// The pathspec of its part, its own files alone when it starts later.
    fn pathspec(&self, ctx: &PromptContext) -> String {
        if self.start.is_some() {
            crate::profile::literal_pathspec(&self.own)
        } else {
            ctx.pathspec(self.profile, &self.own)
        }
    }
}

/// One part of a round: a profile with its plan, the files of its part and its slices.
pub type Part<'a> = ((&'a Profile, &'a Plan), &'a [String], &'a [Slice]);

/// One task per planned lens of `profile` for `round`, over what it reads of the part `files`
/// ([`Profile::reads`]), told what the pool holds; a sliceable lens once per slice of `slices`
/// ([`with_data`]). Later rounds send only what [`Rounds::sends`] allows (realm @nick/craft, node
/// #625).
///
/// # Errors
/// When a prompt cannot be rendered or the findings schema read.
pub fn tasks(
    ctx: &PromptContext,
    at: (&Profile, &Plan),
    files: &[String],
    slices: &[Slice],
    rounds: &Rounds,
) -> Result<Vec<Task>, ContentError> {
    round_tasks(ctx, &[(at, files, slices)], rounds)
}

/// The round's tasks over every one of `parts`, each part's dispatches as [`tasks`] plans them; the
/// dispatches different profiles make of one lens over one part of the change are one check, one
/// task (realm @nick/craft, node #845; [`merge`]).
///
/// # Errors
/// As [`tasks`].
pub fn round_tasks(
    ctx: &PromptContext,
    parts: &[Part<'_>],
    rounds: &Rounds,
) -> Result<Vec<Task>, ContentError> {
    let prior = prompts::prior_found_summary(&rounds.pool);
    let all: Vec<Dispatch<'_>> = parts
        .iter()
        .flat_map(|(at, files, slices)| dispatches(*at, files, slices))
        .filter(|d| rounds.sends(d.profile, d.lens, &d.key()))
        .filter_map(|d| rounds.narrow.cut(d))
        .collect();
    merge::checks(all)
        .iter()
        .map(|check| lens_task(ctx, check, rounds, &prior))
        .collect()
}

/// Every dispatch the plans of `run` make of the whole change, whatever round sends it.
pub(crate) fn planned<'a>(run: &'a RunState, profiles: &'a [Profile]) -> Vec<Dispatch<'a>> {
    run.tracks
        .iter()
        .zip(profiles)
        .filter_map(|(t, p)| Some((t, (p, t.plan.as_ref()?))))
        .flat_map(|(t, at)| dispatches(at, &t.read_paths(), run.units.slices(&t.profile)))
        .collect()
}

/// What the plan of one part dispatches, before a round takes its own of it.
fn dispatches<'a>(
    (profile, plan): (&'a Profile, &'a Plan),
    files: &[String],
    slices: &[Slice],
) -> Vec<Dispatch<'a>> {
    let mut out = Vec::new();
    for lens in &plan.lenses {
        // A lens that judges the change as a whole (`WHOLE_DIFF_LENSES` in integrations/shared/lens-scope.mjs, the
        // profile's `wholeDiff`), one marked `unsliced` (the runbook lens) or one reading metrics is
        // never sliced.
        let whole = profile
            .lens(lens)
            .is_none_or(|l| l.metrics || l.whole_diff || l.unsliced);
        // A per-file lens of the general profile reads no data file (realm @nick/craft, node #625).
        if profile.reads_nothing(lens, files) {
            continue;
        }
        let own = profile.reads(lens, files);
        let at = |slice| Dispatch {
            profile,
            plan,
            lens,
            own: own.clone(),
            slice,
            start: None,
        };
        if slices.is_empty() || whole {
            out.push(at(None));
            continue;
        }
        let over = with_data(profile, &own, slices);
        out.extend(over.into_iter().map(|s| at(Some(s))));
    }
    out
}

/// The key of the dispatch over a sliced part's data.
/// It opens with `/`, which no directory or unit slice key does: both are repository-relative.
pub(crate) const DATA_SLICE: &str = "/data files";

/// The slices a lens reading `own` runs over: `slices`, and, as no slice of a profile taking the
/// rest carries its data or prose, one more over what of them `own` holds — the security lens's, read
/// once, not beside every slice (realm @nick/craft, nodes #625, #934).
fn with_data(profile: &Profile, own: &[String], slices: &[Slice]) -> Vec<(usize, Slice)> {
    let mut out: Vec<(usize, Slice)> = slices.iter().cloned().enumerate().collect();
    let data: Vec<String> = own
        .iter()
        .filter(|f| profile.detect.rest && crate::coverage::whole_only(f))
        .cloned()
        .collect();
    if !data.is_empty() {
        out.push((slices.len(), Slice::loose(DATA_SLICE.into(), data)));
    }
    out
}

/// A dispatch's key: its lens's, and its slice's when sliced.
pub(crate) fn key_of(profile: &str, lens: &str, slice: Option<&str>) -> String {
    let k = lens_key(profile, lens);
    match slice {
        Some(s) => format!("{k}{SLICE_SEP}{s}"),
        None => k,
    }
}

/// The lens of `profile` a dispatch's `key` names, with its slice; `None` for another profile's.
pub(crate) fn lens_and_slice<'k>(profile: &str, key: &'k str) -> Option<&'k str> {
    key.strip_prefix(&lens_key(profile, ""))
}

/// The answer schema of `profile`'s `lens`, for a round's dispatch and one the critic admits: a
/// metrics-or-nothing lens's findings carry the numbers they rest on; a lens confined to a unit
/// batch (`units`) answers with its questions about other units beside its findings.
///
/// # Errors
/// When the schema is missing.
pub(crate) fn answer_schema(
    profile: &Profile,
    lens: &str,
    units: bool,
) -> Result<Value, ContentError> {
    if profile.metrics_only(lens) {
        return crate::complexity::findings_schema();
    }
    let schema = content::schema(if units { "unit-findings" } else { "findings" })?;
    // A lens handed the memory's records says what it set aside, [] for nothing (realm
    // @nick/craft, node #874); the negative-space lens is handed none.
    Ok(if lens == "negative-space" {
        schema
    } else {
        crate::memory::requiring_set_aside(schema)
    })
}

/// One check's task: its dispatches, one or more profiles' of one lens over one part, as one
/// agent on the strongest of their models and on their lens agent when they share one.
fn lens_task(
    ctx: &PromptContext,
    check: &[Dispatch<'_>],
    rounds: &Rounds,
    prior: &str,
) -> Result<Task, ContentError> {
    let round = rounds.round;
    let first = check
        .first()
        .ok_or_else(|| ContentError::UnknownFile("a check of no lens".into()))?;
    let (profile, lens) = (first.profile, first.lens);
    // The dispatches of one check start at one commit.
    let ctx = &*rounds.narrow.context(ctx, first.start.as_ref());
    let told: Vec<(String, std::borrow::Cow<'_, Plan>)> = check
        .iter()
        .map(|d| {
            let files = d.start.is_some().then(|| d.files());
            (d.pathspec(ctx), narrow::plan_over(d.plan, files))
        })
        .collect();
    let members: Vec<LensIn<'_>> = check
        .iter()
        .zip(&told)
        .map(|(d, (pathspec, plan))| LensIn {
            profile: d.profile,
            lens,
            plan,
            pathspec,
            prior,
        })
        .collect();
    let slices: Option<Vec<&Slice>> = first.slice.as_ref().map(|_| {
        check
            .iter()
            .filter_map(|d| d.slice.as_ref().map(|(_, s)| s))
            .collect()
    });
    let units = first
        .slice
        .as_ref()
        .is_some_and(|(_, s)| !s.units.is_empty());
    let schema = answer_schema(profile, lens, units)?;
    let model = merge::strongest(
        check
            .iter()
            .map(|d| d.profile.lens(lens).map_or(Model::Opus, |l| l.model)),
    );
    let (id, label) = match &first.slice {
        None => (String::new(), String::new()),
        // The label shown to hosts and the TUI spells the directory the repository named; the
        // raw key stays the slice's data (realm @nick/craft, node #884).
        Some((i, s)) => (
            format!("-s{i}"),
            format!(" {}", crate::plain::visible(&s.key)),
        ),
    };
    let names: Vec<&str> = check.iter().map(|d| d.profile.id.as_str()).collect();
    let shown = prompts::merged_memory_shown(ctx, &members, slices.as_deref())?;
    let mut task = Task::new(
        format!("lens-{}-{lens}-r{round}{id}", profile.id),
        format!("lens:{}:{lens} r{round}{label}", names.join("+")),
        prompts::merged_lens_prompt(ctx, &members, slices.as_deref())?,
        model,
        schema,
        TaskKind::Lens {
            profile: profile.id.clone(),
            lens: lens.to_owned(),
            round,
            slice: first.slice.as_ref().map(|(_, s)| s.key.clone()),
            with: names.iter().skip(1).map(|&n| n.to_owned()).collect(),
        },
    );
    // Only the lenses name the profile's agent, and not a metrics lens, which judges from the
    // numbers in its prompt alone; the scout, the dedup and the verifiers name none, and each host
    // picks the agent for those. A check over profiles that name different agents runs on the
    // host's.
    task.agent_type = merge::shared_agent(check.iter().map(|d| d.profile.agent_of(lens)));
    task.marks.consumers = crate::validate::listed(&task.prompt, &ctx.consumers);
    task.marks.memory_shown = shown;
    Ok(task)
}

/// Records on `kept` that another lens filed the very same finding, as `noteExactCopy`, the round
/// the copy was raised in, and that the copy was a missing test.
fn note_exact_copy(kept: &mut Value, copy: &Value) {
    let had = std::mem::take(kept);
    *kept = crate::dedup::with_rounds(had.clone(), &[&had, copy]);
    // A missing test folded in as a copy keeps the finding out of the test-strength hold (node #986).
    if let Some(obj) = kept.as_object_mut() {
        crate::harm::test_strength::carry_missing(obj, &[&had, copy]);
    }
    let src = |v: &Value| v.get("source").and_then(Value::as_str).map(str::to_owned);
    let Some(theirs) = src(copy).filter(|s| !s.is_empty()) else {
        return;
    };
    if src(kept).as_deref() == Some(theirs.as_str()) {
        return;
    }
    let mut had: Vec<Value> = match kept.get("sources").and_then(Value::as_array) {
        Some(a) => a.clone(),
        None => vec![kept.get("source").cloned().unwrap_or(Value::Null)],
    };
    let claims = group_claims([&*kept, copy]);
    let more = claims.len() > claim_count(kept);
    let Some(obj) = kept.as_object_mut() else {
        return;
    };
    if !had.contains(&Value::String(theirs.clone())) {
        had.push(Value::String(theirs));
        obj.insert("sources".into(), Value::Array(had));
    }
    if more {
        obj.insert("harmClaims".into(), Value::Array(claims));
    }
}

/// One lens finding as the pool keeps it: its lens as `source`, its profile, its first round.
fn pooled(found: &Value, profile: &str, lens: &str, round: u32) -> Value {
    let mut f: Map<String, Value> = found.as_object().cloned().unwrap_or_default();
    f.insert("source".into(), Value::String(lens.to_owned()));
    f.insert("profile".into(), Value::String(profile.to_owned()));
    f.insert("foundInRound".into(), Value::from(round));
    crate::dedup::stamped(Value::Object(f), crate::dedup::LENS, Some(round))
}

impl Rounds {
    /// Takes the answers of a round's lens tasks into the pool; returns how many new findings
    /// each profile that dispatched a lens added (none: that profile's loop is dry). A finding of a
    /// check that carries several profiles' dispatches is the one of theirs `owners` names for its
    /// file ([`Owners::of`]) — its lens and profile, the dispatch sent again when it was new (realm
    /// @nick/craft, node #845). Every dispatch the check carries is recorded as sent, answered or a
    /// hole.
    pub fn absorb(&mut self, tasks: &[Task], owners: &Owners) -> BTreeMap<String, usize> {
        let mut fresh: Vec<Value> = Vec::new();
        let mut added: BTreeMap<String, usize> = BTreeMap::new();
        let before: BTreeSet<String> = self.pool.iter().map(key).collect();
        let mut again: Vec<String> = Vec::new();
        let (mut returned, mut raw) = (0, 0);
        for t in tasks {
            let TaskKind::Lens {
                lens, round, slice, ..
            } = &t.kind
            else {
                continue;
            };
            let Some((_, members)) = t.kind.lens_members() else {
                continue;
            };
            let keys: Vec<String> = members
                .iter()
                .map(|p| {
                    let k = lens_key(p, lens);
                    slice
                        .as_ref()
                        .map_or(k.clone(), |s| format!("{k}{SLICE_SEP}{s}"))
                })
                .collect();
            for p in &members {
                added.entry((*p).to_owned()).or_insert(0);
            }
            let mut answer = None;
            for k in &keys {
                answer = self.answered(t, k);
            }
            self.note_lines(t, answer.is_some());
            let Some(answer) = answer else {
                continue;
            };
            returned += 1;
            let found = answer.get("findings").and_then(Value::as_array);
            for f in found.into_iter().flatten() {
                raw += 1;
                let file = f.get("file").and_then(Value::as_str).unwrap_or("");
                let Some((profile, k)) = owners
                    .of(file, &members)
                    .and_then(|i| Some((*members.get(i)?, keys.get(i)?)))
                else {
                    continue;
                };
                if !before.contains(&key(f)) && rerun::warrants_rerun(f) && !again.contains(k) {
                    again.push(k.clone());
                }
                let f = pooled(f, profile, lens, *round);
                let at = key(&f);
                if let Some(g) = self
                    .pool
                    .iter_mut()
                    .chain(fresh.iter_mut())
                    .find(|g| key(g) == at)
                {
                    note_exact_copy(g, &f);
                } else {
                    fresh.push(f);
                    *added.entry(profile.to_owned()).or_insert(0) += 1;
                }
            }
        }
        self.yields.push(RoundYield {
            round: self.round,
            // The lens dispatches only: an extra lens beside the round is the consumer's agent.
            agents: tasks
                .iter()
                .filter(|t| matches!(t.kind, TaskKind::Lens { .. }))
                .count(),
            returned,
            new_findings: fresh.len(),
            raw: Some(raw),
        });
        self.pool.extend(fresh);
        self.rerun = Some(again);
        added
    }

    /// Takes the CONSUMERS lines `other` (these rounds with more answers absorbed) holds as
    /// shown, marked and left; returns its pool.
    pub(crate) fn take_consumers(&mut self, other: Self) -> Vec<Value> {
        self.consumers_shown = other.consumers_shown;
        self.consumers_marked = other.consumers_marked;
        self.consumers_left = other.consumers_left;
        self.consumers_unanswered = other.consumers_unanswered;
        other.pool
    }

    /// Notes the CONSUMERS lines lens task `t` was shown: when it `answered`, those it marked and
    /// those it left; else as shown to a lens that did not answer.
    pub(crate) fn note_lines(&mut self, t: &Task, answered: bool) {
        for site in &t.marks.consumers {
            let into = if !answered {
                &mut self.consumers_unanswered
            } else if t.marks.unmarked.contains(site) {
                &mut self.consumers_left
            } else {
                &mut self.consumers_marked
            };
            for list in [into, &mut self.consumers_shown] {
                if !list.contains(site) {
                    list.push(site.clone());
                }
            }
        }
    }

    /// The CONSUMERS lines no lens shown them marked, in the order they were left.
    #[must_use]
    pub fn unmarked(&self) -> Vec<String> {
        self.consumers_left
            .iter()
            .filter(|s| !self.consumers_marked.contains(s))
            .cloned()
            .collect()
    }

    /// The CONSUMERS lines shown only to lens tasks that did not answer: no answered lens marked
    /// or left them.
    #[must_use]
    pub fn unanswered(&self) -> Vec<String> {
        self.consumers_unanswered
            .iter()
            .filter(|s| !self.consumers_marked.contains(s) && !self.consumers_left.contains(s))
            .cloned()
            .collect()
    }

    /// The lines of `listed` no lens task was shown, in `listed`'s order: under unit mode, those
    /// outside every confined lens's units, which only the seam pass reads.
    #[must_use]
    pub fn unshown(&self, listed: &[String]) -> Vec<String> {
        listed
            .iter()
            .filter(|s| !self.consumers_shown.contains(s))
            .cloned()
            .collect()
    }

    /// Records the dispatch of the lens keyed `k` and whether it answered; its answer if it did.
    fn answered<'t>(&mut self, t: &'t Task, k: &str) -> Option<&'t Value> {
        if !self.expected.iter().any(|e| e == k) {
            self.expected.push(k.to_owned());
        }
        let Some(answer) = t.answer.as_ref().filter(|_| t.state == TaskState::Answered) else {
            let why = t
                .error
                .clone()
                .unwrap_or_else(|| "returned no result (skipped or died without an error)".into());
            self.failures.insert(k.to_owned(), why);
            // A dispatch that dies is a hole whatever an earlier round's answer was: a later round
            // reruns one only on what it found, so the answer it owed is lost (realm @nick/craft,
            // node #625).
            self.returned.retain(|r| r != k);
            return None;
        };
        if !self.returned.iter().any(|r| r == k) {
            self.returned.push(k.to_owned());
        }
        Some(answer)
    }

    /// The lenses of `profile` whose last dispatch gave no answer — never answered, or died in a
    /// later round after answering in an earlier one —, each with why.
    #[must_use]
    pub fn holes(&self, profile: &str) -> Vec<String> {
        self.holes_of(profile).into_iter().map(|(_, h)| h).collect()
    }

    /// [`Self::holes`], each beside the id of the lens it is, its slice cut off.
    #[must_use]
    pub fn holes_of(&self, profile: &str) -> Vec<(String, String)> {
        let prefix = lens_key(profile, "");
        self.expected
            .iter()
            .filter(|k| !self.returned.contains(k))
            .filter_map(|k| {
                let lens = k.strip_prefix(&prefix)?;
                let why = self.failures.get(k).map_or(
                    "returned no result (skipped or died without an error)",
                    String::as_str,
                );
                let id = lens.split(SLICE_SEP).next().unwrap_or(lens);
                // A sliced lens names the directory the repository chose: spelled in the line
                // "Not run" and the gaps show (realm @nick/craft, node #884).
                Some((
                    id.to_owned(),
                    format!("{}: {why}", crate::plain::visible(lens)),
                ))
            })
            .collect()
    }

    /// Whether the dispatch of `profile`'s `lens` over `slice` (`None`, its whole part) was sent
    /// and never returned: a hole.
    #[must_use]
    pub fn left_hole(&self, profile: &str, lens: &str, slice: Option<&str>) -> bool {
        let k = lens_key(profile, lens);
        let k = slice.map_or_else(|| k.clone(), |s| format!("{k}{SLICE_SEP}{s}"));
        self.expected.contains(&k) && !self.returned.contains(&k)
    }

    /// The lenses of `profile`'s plan that answered: a sliced one on every slice it was sent.
    #[must_use]
    pub fn ran(&self, profile: &str, plan: &Plan) -> Vec<String> {
        plan.lenses
            .iter()
            .filter(|l| {
                let k = lens_key(profile, l);
                let sliced = format!("{k}{SLICE_SEP}");
                let mut sent = self
                    .expected
                    .iter()
                    .filter(|e| **e == k || e.starts_with(&sliced))
                    .peekable();
                sent.peek().is_some() && sent.all(|e| self.returned.contains(e))
            })
            .cloned()
            .collect()
    }
}

mod budget;
mod merge;
pub(crate) use merge::{declared_by, shared_agent, strongest};
mod owners;
pub use owners::Owners;
#[cfg(test)]
mod budget_tests;
mod rerun;
pub use rerun::resendable;
#[cfg(test)]
mod rerun_tests;
#[cfg(test)]
mod shown_tests;
#[cfg(test)]
mod tests;
