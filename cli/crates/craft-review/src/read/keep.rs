//! The read entries a submit keeps as its lens tasks settle.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use craft_step::ledger::{self, Line};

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

/// The models the host said answered each attempt of each task that answered, by its id, as the
/// task ledger in `dir` holds them; a task with none, or a ledger that does not read, is absent.
fn answered_by(dir: &Path) -> BTreeMap<String, Vec<Vec<String>>> {
    let mut out: BTreeMap<String, Vec<Vec<String>>> = BTreeMap::new();
    for line in ledger::read(dir).map(|r| r.lines).unwrap_or_default() {
        if let Line::Attempt(a) = line
            && a.got == "answered"
        {
            let mut models = a.models;
            models.sort();
            models.dedup();
            out.entry(a.id).or_default().push(models);
        }
    }
    out
}

/// The models that gave `task` the answer it settled with: those of the one answered attempt the
/// ledger gained since the last submit that left the task pending (`asked`, the count it held
/// then). A task asked again — an answer refused, a stop that held it — keeps its earlier
/// attempts' lines, and the line of the attempt whose answer was taken may never have landed (a
/// driver killed before writing it): unless exactly one answered line came since, its models are
/// unknown, never another attempt's.
fn answered<'a>(
    task: &Task,
    by: &'a BTreeMap<String, Vec<Vec<String>>>,
    asked: &BTreeMap<String, usize>,
) -> &'a [String] {
    let lines = by.get(&task.id).map_or(&[][..], Vec::as_slice);
    let seen = asked.get(&task.id).copied().unwrap_or_default();
    match lines.get(seen..) {
        Some([one]) => one,
        _ => &[],
    }
}

/// The entries of one settled lens `task`, which the models `by` answered: one per profile it carries,
/// each with the files of that profile's part it was given; none for a task of another kind.
fn entries_of(run: &RunState, task: &Task, profiles: &[Profile], by: &[String]) -> Vec<ReadEntry> {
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
                answered_by: by.to_vec(),
                complete: answered && rubric,
            }
        })
        .collect()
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
    let answered = answered_by(dir);
    if !settled.is_empty()
        && let Ok(profiles) = Profile::all()
    {
        let ids: BTreeSet<&str> = settled.iter().map(|t| t.id.as_str()).collect();
        run.read.entries.retain(|e| !ids.contains(e.task.as_str()));
        for t in &settled {
            let by = self::answered(t, &answered, &run.read.asked);
            let entries = entries_of(run, t, &profiles, by);
            run.read.entries.extend(entries);
        }
    }
    // What each lens task still pending has been answered so far, for the submit that settles it.
    let pending = run
        .tasks
        .iter()
        .filter(|t| t.pending() && t.kind.lens_members().is_some());
    run.read.asked = pending
        .map(|t| (t.id.clone(), answered.get(&t.id).map_or(0, Vec::len)))
        .filter(|(_, n)| *n > 0)
        .collect();
}
