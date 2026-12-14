//! The read entries a submit keeps as its lens tasks settle.

use std::collections::BTreeSet;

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

/// The entries of one settled lens `task`: one per profile it carries, each with the files of that
/// profile's part it was given; none for a task of another kind.
fn entries_of(run: &RunState, task: &Task, profiles: &[Profile]) -> Vec<ReadEntry> {
    let Some((lens, members)) = task.kind.lens_members() else {
        return Vec::new();
    };
    let (round, slice) = if let TaskKind::Lens { round, slice, .. } = &task.kind {
        (*round, slice.clone().unwrap_or_default())
    } else {
        (0, String::new())
    };
    let answered = task.state == TaskState::Answered;
    let rubric = !crate::rubric_read::judged_without(&run.context, task, profiles);
    members
        .into_iter()
        .map(|p| {
            let part = Some(slice.as_str()).filter(|s| !s.is_empty());
            let files = crate::task_ledger::own_files(run, p, part);
            let profile = profiles.iter().find(|x| x.id == p);
            let brief = profile
                .zip(run.plan_of(p))
                .map_or_else(String::new, |(pr, plan)| {
                    let pathspec = run.context.pathspec(pr, &files);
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
                        path,
                        blob: String::new(),
                    })
                    .collect(),
                brief,
                model: model_of(task),
                complete: answered && rubric,
            }
        })
        .collect()
}

/// Keeps an entry for each lens task this submit settled (`before`, the ids pending before it),
/// in place of any an earlier settling of the same task left: a task a stop put back to pending
/// and a resume answered is read as it ended.
pub(crate) fn keep(run: &mut RunState, before: &[String]) {
    let settled: Vec<Task> = craft_step::ledger::newly_settled(before, &run.tasks)
        .into_iter()
        .filter(|t| t.kind.lens_members().is_some())
        .cloned()
        .collect();
    if settled.is_empty() {
        return;
    }
    let Ok(profiles) = Profile::all() else {
        return;
    };
    let ids: BTreeSet<&str> = settled.iter().map(|t| t.id.as_str()).collect();
    run.read.entries.retain(|e| !ids.contains(e.task.as_str()));
    for t in &settled {
        let entries = entries_of(run, t, &profiles);
        run.read.entries.extend(entries);
    }
}
