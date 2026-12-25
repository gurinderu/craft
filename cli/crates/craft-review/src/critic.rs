//! The completeness critic, as `criticPhase` in `integrations/shared/review-critic.mjs` runs it: once the pool is
//! verified, a profile whose plan is large or security-sensitive asks one critic which lenses of
//! its roster that did not run should have; each it names runs once, unless the optional pass or
//! the surface gate refuses it (said in a note, never dispatched); what those lenses find that the
//! pool does not hold is deduplicated and verified like the rest. A light pass runs no critic
//! (realm @nick/craft, node #295). The engine's budget gate has no counterpart: the CLI keeps no
//! token budget, as the engine skips the gate when it has none.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::agent::Model;
use crate::content::{self, ContentError};
use crate::plan::Plan;
use crate::profile::Profile;
use crate::prompts::{self, CriticIn, LensIn};
use crate::rounds::key;
use crate::settle::Tier;
use crate::state::{RunState, Task, TaskKind, TaskState, finding_profile};

mod admit;
#[cfg(test)]
mod allowed_tests;
#[cfg(test)]
mod marks_tests;
#[cfg(test)]
mod merged_tests;
#[cfg(test)]
mod metrics_tests;
#[cfg(test)]
mod tests;

pub(crate) use admit::followups;

/// Where the critic stands in a run.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Stage {
    /// Not asked yet.
    #[default]
    Before,
    /// Asked, or its lenses dispatched.
    Asked,
    /// Its lenses' findings are being deduplicated and verified.
    Verifying,
    Done,
}

/// The critic's part of a run.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Critic {
    pub stage: Stage,
    /// What verification settled before the critic's lenses ran, kept while theirs is verified.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub settled_before: Vec<Value>,
    /// Each critic's line on what else was likely missed, `coverage complete` left out.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    /// The lenses it admitted, each as `profile:lens`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lenses: Vec<String>,
}

/// Whether the plan calls for a critic: a large diff, or a security-sensitive one.
fn in_scope(plan: &Plan) -> bool {
    plan.size_bucket == "large" || plan.security_sensitive
}

/// The lenses a critic may name: the roster's that the plan did not run. A metrics-or-nothing lens
/// is no candidate while the run's code-metrics index is not ready (`metrics`), picked or not:
/// nothing it would read is there; nor is a lens that reads nothing of the profile's part `files`,
/// a per-file lens over a part of nothing but data. A lens held back for want of its diff signal is
/// one (realm @nick/craft, node #625); one the reviewer's profile turned off is not (node #644),
/// nor one its allowed list leaves out (node #844).
pub(crate) fn candidates(
    profile: &Profile,
    plan: &Plan,
    metrics: bool,
    files: &[String],
) -> Vec<String> {
    let no_index = crate::plan::unindexed(profile, metrics);
    profile
        .roster()
        .into_iter()
        .filter(|l| {
            !plan.lenses.contains(l)
                && !plan.metrics_dropped.contains(l)
                // The reviewer's profile turned it off: no critic buys it back (realm
                // @nick/craft, node #644).
                && !plan.profile_off.contains(l)
                // Nor one the reviewer's allowed list does not name (node #844).
                && plan.allowed.as_ref().is_none_or(|a| a.widened || a.listed.contains(l))
                && !profile.reads_nothing(l, files)
                && !no_index.contains(l)
        })
        .collect()
}

/// Whether the run's code-metrics index is ready, as the plan judged it ([`crate::complexity`]).
pub(crate) fn metrics_ready(run: &RunState) -> bool {
    crate::complexity::ready(crate::complexity::look(&run.context).as_ref())
}

/// One critic per profile whose plan calls for it and has a lens left to name; none on a light pass.
///
/// # Errors
/// When a prompt cannot be rendered or the critic schema read.
pub(crate) fn tasks(run: &RunState, profiles: &[Profile]) -> Result<Vec<Task>, ContentError> {
    if run.light {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    let metrics = metrics_ready(run);
    for (track, p) in run.tracks.iter().zip(profiles) {
        // Nor of a part the reviewer's allowed list left with no lens: it stays the gap the report
        // names (realm @nick/craft, node #844).
        let Some(plan) = track
            .plan
            .as_ref()
            .filter(|plan| in_scope(plan) && !plan.left_with_no_lens())
        else {
            continue;
        };
        let candidates = candidates(p, plan, metrics, &track.read_paths());
        if candidates.is_empty() {
            continue;
        }
        let tier = |want: Tier| {
            run.settled
                .iter()
                .filter(|f| finding_profile(run, f) == p.id && Tier::of(f) == want)
                .count()
        };
        let at = CriticIn {
            lang: &p.lang,
            lenses: &plan.lenses,
            confirmed: tier(Tier::Confirmed),
            suspected: tier(Tier::Suspected),
            candidates: &candidates,
        };
        out.push(Task::new(
            format!("critic-{}", p.id),
            format!("critic:{}", p.id),
            prompts::critic_prompt(&run.context, &at)?,
            Model::Opus,
            content::schema("critic")?,
            TaskKind::Critic {
                profile: p.id.clone(),
            },
        ));
    }
    Ok(out)
}

/// The task of `lens`, admitted by the critic of each of `members` — one check over their parts
/// when more than one admitted it (realm @nick/craft, node #845) —, told how many findings the
/// earlier lenses of their profiles produced.
fn lens_task(
    run: &RunState,
    members: &[(&Profile, &Plan)],
    lens: &str,
) -> Result<Task, ContentError> {
    let ((first, _), rest) = members
        .split_first()
        .ok_or_else(|| ContentError::UnknownFile(format!("the critic's lens {lens}")))?;
    let pooled = run
        .rounds
        .pool
        .iter()
        .filter(|f| members.iter().any(|(p, _)| finding_profile(run, f) == p.id))
        .count();
    let prior = prompts::critic_prior(pooled)?;
    let pathspecs: Vec<String> = members
        .iter()
        .map(|(p, _)| {
            let track = run
                .track(&p.id)
                .map_or_default(crate::state::Track::read_paths);
            run.context.pathspec(p, &p.reads(lens, &track))
        })
        .collect();
    let ins: Vec<LensIn<'_>> = members
        .iter()
        .zip(&pathspecs)
        .map(|((profile, plan), pathspec)| LensIn {
            profile,
            lens,
            plan,
            pathspec,
            prior: &prior,
        })
        .collect();
    let names: Vec<&str> = members.iter().map(|(p, _)| p.id.as_str()).collect();
    let mut task = Task::new(
        format!("critic-lens-{}-{lens}", first.id),
        format!("lens:{}:{lens} (critic)", names.join("+")),
        prompts::merged_lens_prompt(&run.context, &ins, None)?,
        crate::rounds::strongest(
            members
                .iter()
                .map(|(p, _)| p.lens(lens).map_or(Model::Opus, |l| l.model)),
        ),
        crate::rounds::answer_schema(first, lens, false)?,
        TaskKind::CriticLens {
            profile: first.id.clone(),
            lens: lens.to_owned(),
            with: rest.iter().map(|(p, _)| p.id.clone()).collect(),
        },
    );
    task.agent_type = crate::rounds::shared_agent(members.iter().map(|(p, _)| p.agent_of(lens)));
    task.marks.consumers = crate::validate::listed(&task.prompt, &run.context.consumers);
    task.marks.memory_shown = prompts::merged_memory_shown(&run.context, &ins, None)?;
    Ok(task)
}

/// What the admitted lenses found that the pool does not hold, each once, its `source` the lens
/// and its `profile` the critic's — of a check over several profiles' parts, the one whose part
/// holds its file, else the first —; each lens that gave no findings is named in `not_run` for
/// each profile it ran for, a metrics-only one in `capped`, as the rounds name theirs. The
/// CONSUMERS lines each lens was shown are noted as the rounds note a lens's.
pub(crate) fn fresh(run: &mut RunState, profiles: &[Profile]) -> Vec<Value> {
    let mut seen: Vec<String> = run.rounds.pool.iter().map(key).collect();
    let owners = run.owners();
    let mut out = Vec::new();
    for t in &run.tasks {
        let TaskKind::CriticLens { .. } = &t.kind else {
            continue;
        };
        let Some((lens, members)) = t.kind.lens_members() else {
            continue;
        };
        let found = t
            .answer
            .as_ref()
            .filter(|_| t.state == TaskState::Answered)
            .and_then(|a| a.get("findings"))
            .and_then(Value::as_array);
        run.rounds.note_lines(t, found.is_some());
        let Some(found) = found else {
            let why = t
                .error
                .as_deref()
                .map(str::trim)
                .filter(|e| !e.is_empty())
                .unwrap_or(crate::gaps::CRITIC_DEAD);
            for profile in &members {
                let gap = profiles
                    .iter()
                    .any(|p| p.id == *profile && p.metrics_only(lens));
                if gap {
                    run.capped
                        .push(crate::gaps::critic_dead(profile, lens, why));
                } else {
                    run.not_run
                        .push(format!("{profile} critic follow-up lens {lens} — {why}"));
                }
            }
            continue;
        };
        for f in found {
            let file = f.get("file").and_then(Value::as_str).unwrap_or("");
            let profile = owners
                .of(file, &members)
                .and_then(|i| members.get(i).copied())
                .unwrap_or_default();
            let mut f = f.as_object().cloned().unwrap_or_default();
            f.insert("source".into(), Value::String(lens.to_owned()));
            f.insert("profile".into(), Value::String(profile.to_owned()));
            f.insert("foundBy".into(), Value::from("critic"));
            let f = Value::Object(f);
            let k = key(&f);
            if !seen.contains(&k) {
                seen.push(k);
                out.push(f);
            }
        }
    }
    out
}

/// The tasks of the critic's verification pass under ids of their own: the first pass's answer
/// files stay where they are, and an id reused would read them.
pub(crate) fn relabel(run: &RunState, tasks: &mut [Task]) {
    if run.critic.stage != Stage::Verifying {
        return;
    }
    for t in tasks.iter_mut().filter(|t| !t.id.starts_with("critic-")) {
        t.id = format!("critic-{}", t.id);
    }
}

/// The report's account of what the critics said beyond their lenses, word for word but plain
/// ([`crate::plain::plain`]), as review.js's `## Coverage gaps`; empty when none said anything.
#[must_use]
pub fn section(run: &RunState) -> String {
    if run.critic.notes.is_empty() {
        return String::new();
    }
    // What the critics wrote, plain: no escape reaches the report.
    let notes: Vec<String> = run
        .critic
        .notes
        .iter()
        .map(|n| crate::plain::plain(n))
        .collect();
    format!("\n## Coverage gaps\n\n{}\n", notes.join(" · "))
}
