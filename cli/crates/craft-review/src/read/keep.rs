//! The read entries a submit keeps as its lens tasks settle.

use std::collections::BTreeSet;
use std::path::Path;

use super::answered::{Answered, Asked, answered, answered_by};
use super::{ReadEntry, ReadFile, brief_digest, memory_digest, rule_sources};
use crate::profile::Profile;
use crate::state::{RunState, Task, TaskKind, TaskState};

/// The model a task was asked for, as its token.
fn model_of(task: &Task) -> String {
    serde_json::to_value(task.model)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// The entries of one settled lens `task`, which `by` answered: one per profile it carries,
/// each with the files of that profile's part it was given; none for a task of another kind.
fn entries_of(
    run: &RunState,
    task: &Task,
    profiles: &[Profile],
    by: Option<&Answered>,
) -> Vec<ReadEntry> {
    let Some((lens, members)) = task.kind.lens_members() else {
        return Vec::new();
    };
    let (round, slice) = if let TaskKind::Lens { round, slice, .. } = &task.kind {
        (*round, slice.clone().unwrap_or_default())
    } else {
        (0, String::new())
    };
    let answered = task.state == TaskState::Answered;
    let all = super::held::all(&run.memory);
    let rubric = !crate::rubric_read::judged_without(&run.context, task, profiles);
    let mut entries: Vec<ReadEntry> = members
        .into_iter()
        .map(|p| {
            let part = Some(slice.as_str()).filter(|s| !s.is_empty());
            let start = run
                .rounds
                .narrow
                .start(&crate::rounds::key_of(p, lens, part));
            let files = crate::task_ledger::own_files(run, (p, lens), part);
            let profile = profiles.iter().find(|x| x.id == p);
            let brief = profile
                .zip(run.plan_of(p))
                .map_or_else(String::new, |(pr, plan)| {
                    let pathspec = match start {
                        Some(_) => crate::profile::literal_pathspec(&files),
                        None => run.context.pathspec(pr, &files),
                    };
                    let top = std::path::Path::new(run.context.top());
                    let rules = rule_sources(top, &run.diff.head, &plan.repo_rules);
                    brief_digest(&run.context, (pr, lens), plan, &pathspec, &rules)
                });
            ReadEntry {
                profile: p.to_owned(),
                lens: lens.to_owned(),
                task: task.id.clone(),
                round,
                slice: slice.clone(),
                files: files
                    .into_iter()
                    .map(|path| ReadFile {
                        memory: memory_digest(&run.context.memory, &path),
                        records: super::held::over(&run.context.memory, &all, &path),
                        path,
                        blob: String::new(),
                    })
                    .collect(),
                since: start.map_or_default(|s| s.commit.clone()),
                brief,
                model: model_of(task),
                answered: by.cloned(),
                // A lens that left lines of its consumers list unmarked did not finish its read.
                complete: answered && rubric && task.marks.unmarked.is_empty(),
            }
        })
        .collect();
    // A task over several profiles is one prompt, every member's part in it — its consumers block
    // and its memory among them: each member read all of it.
    if entries.len() > 1 {
        let briefs: Vec<&str> = entries.iter().map(|e| e.brief.as_str()).collect();
        let whole = super::digest::merged(&briefs);
        for e in &mut entries {
            e.brief.clone_from(&whole);
        }
    }
    entries
}

/// Keeps an entry for each lens task this submit settled (`before`, the ids pending before it),
/// in place of any an earlier settling of the same task left: a task a stop put back to pending
/// and a resume answered is read as it ended. The models that answered are read from the task
/// ledger of the run in `dir`.
pub(crate) fn keep(dir: &Path, run: &mut RunState, before: &[String]) {
    let settled: Vec<Task> = craft_step::ledger::newly_settled(before, &run.tasks)
        .into_iter()
        .filter(|t| t.kind.lens_members().is_some())
        .cloned()
        .collect();
    let ledger = answered_by(dir);
    if !settled.is_empty()
        && let Ok(profiles) = Profile::all()
    {
        let ids: BTreeSet<&str> = settled.iter().map(|t| t.id.as_str()).collect();
        run.read.entries.retain(|e| !ids.contains(e.task.as_str()));
        for t in &settled {
            let by = answered(t, ledger.as_ref(), &run.read.asked);
            let entries = entries_of(run, t, &profiles, by.as_ref());
            run.read.entries.extend(entries);
        }
    }
    // What each lens task not answered has been answered so far — pending, or failed and possibly
    // held back to pending by a stop this submit may yet make —, for the submit that settles it.
    let open = run
        .tasks
        .iter()
        .filter(|t| t.state != TaskState::Answered && t.kind.lens_members().is_some());
    run.read.asked = open
        .map(|t| {
            let held = ledger.as_ref().map_or(Asked::Unknown, |by| {
                Asked::Answered(by.get(&t.id).map_or(0, Vec::len))
            });
            (t.id.clone(), held)
        })
        .filter(|(_, held)| *held != Asked::Answered(0))
        .collect();
}
