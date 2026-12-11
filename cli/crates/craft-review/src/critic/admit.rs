//! What a critic's answer admits, as `refuseCriticNames` in `integrations/shared/review-critic.mjs` decides it: a
//! named lens outside the candidates is ignored; one of the optional pass is refused (it is bought
//! by an explicit `optional` request, which plans it, never by a model mid-run), and one the surface gate dropped
//! is refused (realm @nick/craft, node #102) — each said in a note as an uncovered surface — and
//! the rest run.

use craft_store::js::JsStr;
use serde_json::Value;

use super::{candidates, lens_task, metrics_ready};
use crate::content::ContentError;
use crate::profile::Profile;
use crate::state::{RunState, Task, TaskKind, TaskState, Track};

/// What a critic's answer says, read loosely: the lenses it named and its note.
fn named(answer: &Value) -> (Vec<String>, String) {
    let lenses = answer
        .get("missingLenses")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    let note = answer
        .get("notes")
        .and_then(Value::as_str)
        .unwrap_or("")
        .js_trim()
        .to_owned();
    (lenses, note)
}

/// The lenses `profile`'s critic named that may run; each refused one said in `notes`.
fn admitted(
    p: &Profile,
    plan_dropped: &[String],
    named: &[String],
    notes: &mut Vec<String>,
) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for l in named {
        if out.contains(l) {
            continue;
        }
        if p.lens(l).is_some_and(|x| x.optional) {
            notes.push(format!("[{}] the completeness critic named the optional lens {l} as an uncovered surface for THIS diff — NOT dispatched (the optional pass is bought by an explicit request, not by a model mid-run)", p.id));
        } else if plan_dropped.contains(l) {
            notes.push(format!("[{}] the completeness critic named the surface-gated lens {l} as an uncovered surface for THIS diff — NOT dispatched (the diff does not touch the surface its defect class needs): a visible gap, not a clean pass", p.id));
        } else {
            out.push(l.clone());
        }
    }
    out
}

/// The lenses `p`'s critic named that are candidates (`open`, over the part `files`), each once; a
/// named one that is a candidate but for reading nothing of the part is refused, said in `notes`:
/// its task would render an empty pathspec, the whole change (realm @nick/craft, node #625).
fn open_named(
    (p, plan, metrics): (&Profile, &crate::plan::Plan, bool),
    files: &[String],
    named: Vec<String>,
    notes: &mut Vec<String>,
) -> Vec<String> {
    let open = candidates(p, plan, metrics, files);
    let unread = candidates(p, plan, metrics, &[]);
    let mut out: Vec<String> = Vec::new();
    let mut refused: Vec<String> = Vec::new();
    for l in named {
        if open.contains(&l) && !out.contains(&l) {
            out.push(l);
        } else if !open.contains(&l) && unread.contains(&l) && !refused.contains(&l) {
            notes.push(format!("[{}] the completeness critic named the lens {l}, which reads nothing of this part (data and prose only, read by the whole-diff lenses and security) — NOT dispatched", p.id));
            refused.push(l);
        }
    }
    out
}

/// Whether `tasks` hold a critic follow-up lens of profile `p` that is metrics-only.
pub(super) fn admits_metrics(tasks: &[Task], p: &Profile) -> bool {
    tasks.iter().any(|t| {
        matches!(t.kind, TaskKind::CriticLens { .. })
            && t.kind.lens_members().is_some_and(|(lens, members)| {
                members.contains(&p.id.as_str()) && p.metrics_only(lens)
            })
    })
}

/// The lenses every critic of the run admitted, as tasks; its notes kept for the report and the
/// admitted lenses on the record. A critic that gave no valid answer adds nothing.
///
/// # Errors
/// When a lens prompt cannot be rendered or the findings schema read.
pub(crate) fn followups(
    run: &mut RunState,
    profiles: &[Profile],
) -> Result<Vec<Task>, ContentError> {
    let mut admitted_all: Vec<(&Profile, &crate::plan::Plan, String)> = Vec::new();
    let mut notes = Vec::new();
    let mut gaps = Vec::new();
    let mut lenses_run = Vec::new();
    let metrics = metrics_ready(run);
    for t in &run.tasks {
        let TaskKind::Critic { profile } = &t.kind else {
            continue;
        };
        let (Some(p), Some(plan)) = (
            profiles.iter().find(|p| p.id == *profile),
            run.plan_of(profile),
        ) else {
            continue;
        };
        let Some(answer) = t.answer.as_ref().filter(|_| t.state == TaskState::Answered) else {
            let why = t.error.clone().unwrap_or_else(|| "no answer".into());
            notes.push(format!("the {profile} completeness critic gave no valid answer ({why}): no lens was added on its word"));
            continue;
        };
        let (lenses, note) = named(answer);
        if !note.is_empty() && note != "coverage complete" {
            gaps.push(note);
        }
        let files = run
            .track(profile)
            .map(Track::read_paths)
            .unwrap_or_default();
        let named = open_named((p, plan, metrics), &files, lenses, &mut notes);
        for lens in admitted(p, &plan.surface_dropped, &named, &mut notes) {
            lenses_run.push(format!("{profile}:{lens}"));
            admitted_all.push((p, plan, lens));
        }
    }
    // The same lens two critics admitted, declared by one profile for both, is one check over
    // their parts (realm @nick/craft, node #845).
    let mut checks: Vec<(String, Vec<(&Profile, &crate::plan::Plan)>)> = Vec::new();
    for (p, plan, lens) in admitted_all {
        let shared = checks.iter_mut().find(|(l, members)| {
            *l == lens
                && members.iter().all(|(m, _)| {
                    m.id != p.id
                        && crate::rounds::declared_by(m, &lens)
                            == crate::rounds::declared_by(p, &lens)
                })
        });
        match shared {
            Some((_, members)) => members.push((p, plan)),
            None => checks.push((lens, vec![(p, plan)])),
        }
    }
    let tasks = checks
        .iter()
        .map(|(lens, members)| lens_task(run, members, lens))
        .collect::<Result<Vec<_>, _>>()?;
    run.critic.notes.extend(gaps);
    run.critic.lenses.extend(lenses_run);
    // A metrics lens it admits judges its part as the plan's would, unmeasured files and all.
    crate::complexity::note_unmeasured(run, profiles, |p| admits_metrics(&tasks, p));
    if !run.critic.lenses.is_empty() {
        notes.push(format!(
            "completeness critic → follow-up lenses: {}",
            run.critic.lenses.join(", ")
        ));
    }
    run.notes.extend(notes);
    Ok(tasks)
}
