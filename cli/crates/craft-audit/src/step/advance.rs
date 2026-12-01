//! The run moved on: a pass's lens agents and the dimensions not yet run handed out, then the
//! verifiers of what they found, then its end.

use craft_review::profile::Profile;
use craft_step::Model;

use crate::AuditError;
use crate::kind::AuditKind;
use crate::plan;
use crate::pool;
use crate::prompts;
use crate::prompts::task::Render;
use crate::state::{AuditState, Phase, Task};

/// Hands out the lens agents the pass `s.pass` buys of the jobs no task answered yet.
///
/// # Errors
/// When a prompt or schema cannot be rendered.
pub(super) fn open_pass(s: &mut AuditState, profiles: &[Profile]) -> Result<(), AuditError> {
    if let Some(m) = s.memory.as_mut() {
        m.complete = false;
    }
    s.phase = Phase::Lens;
    // Every task would be INCOMPLETE before its agent ran: none is handed out.
    if prompts::root::unrooted(s) {
        return Ok(());
    }
    // A run its unknown installation kept from handing out anything recalls now, as its start
    // would have.
    if s.memory.is_none() && s.tasks.is_empty() {
        crate::memory::open(s)?;
    }
    let ctx = prompts::context(s);
    let schema = prompts::lens_schema()?;
    let todo = plan::unanswered(plan::jobs(&s.scout, profiles), &s.tasks);
    for job in plan::buy(todo, &s.tasks, s.args.lens_agents) {
        let (Some(p), Some(b)) = (
            plan::profile(profiles, &job.profile),
            plan::batch(&s.scout, &job),
        ) else {
            continue;
        };
        let Some(lens) = p.lens(&job.lens) else {
            continue;
        };
        let files = plan::read_by(p, &job.lens, b).len();
        let Render::Prompt(r) = prompts::task::lens(s, &ctx, profiles, &job)? else {
            continue;
        };
        let mut task = Task::new(
            format!("lens-{}-{}-{}-{}", s.pass, job.profile, job.lens, job.batch),
            format!(
                "{} {} · batch {} ({} file(s))",
                job.profile,
                job.lens,
                job.batch + 1,
                files
            ),
            r.prompt,
            lens.model,
            schema.clone(),
            job.kind(),
        );
        task.agent_type = p.agent_of(&job.lens);
        prompts::rubric::bind(&ctx, &mut task, &r.own);
        s.tasks.push(task);
    }
    open_dimensions(s)?;
    Ok(())
}

/// Hands out each dimension the run selected that no task ran yet, outside the lens-agent budget
/// (realm @nick/craft, node #774); none when they are turned off.
fn open_dimensions(s: &mut AuditState) -> Result<(), AuditError> {
    let Some(d) = s.dimensions.as_ref().filter(|d| !d.skipped) else {
        return Ok(());
    };
    let todo: Vec<String> = d
        .selected
        .iter()
        .filter(|n| crate::dimensions::said::resumable(&s.tasks, n))
        .cloned()
        .collect();
    if todo.is_empty() {
        return Ok(());
    }
    let ctx = prompts::context(s);
    let schema = prompts::dimension_schema()?;
    for name in todo {
        let (model, agent) = crate::dimensions::runs_on(&name);
        let r = prompts::task::dimension(s, &ctx, &name)?;
        let mut task = Task::new(
            format!("dimension-{}-{name}", s.pass),
            format!("dimension {name} · whole scope"),
            r.prompt,
            model,
            schema.clone(),
            AuditKind::Dimension { name },
        );
        task.agent_type = agent;
        prompts::rubric::bind(&ctx, &mut task, &r.own);
        s.tasks.push(task);
    }
    Ok(())
}

/// Moves the run on once none of its tasks is pending: from the lenses to the verifiers of the
/// findings at Medium and above no verifier holds yet, or, with none, to its end; from the
/// verifiers to its end. Says whether the pass ended.
///
/// # Errors
/// When a prompt or schema cannot be rendered.
pub(super) fn advance(s: &mut AuditState, profiles: &[Profile]) -> Result<bool, AuditError> {
    if s.phase != Phase::Lens {
        return crate::memory::advance(s);
    }
    crate::memory::take(s);
    let found = pool::pool(&s.seeds, &s.tasks, &s.scout);
    let groups = if prompts::root::unrooted(s) {
        Vec::new()
    } else {
        pool::batches(&found, &s.tasks)
    };
    let ctx = prompts::context(s);
    let schema = prompts::verify_schema()?;
    let mut fresh = Vec::new();
    for (k, (id, group)) in groups.into_iter().enumerate() {
        let Render::Prompt(r) = prompts::task::verifier(s, &ctx, profiles, &found, (&id, &group))?
        else {
            continue;
        };
        let mut task = Task::new(
            format!("verify-{}-{k}", s.pass),
            format!("verify {} {id} finding(s)", group.len()),
            r.prompt,
            Model::Opus,
            schema.clone(),
            AuditKind::Verify {
                profile: id,
                findings: group,
            },
        );
        prompts::rubric::bind(&ctx, &mut task, &r.own);
        fresh.push(task);
    }
    if fresh.is_empty() {
        s.phase = Phase::Verify;
        return crate::memory::advance(s);
    }
    s.tasks.extend(fresh);
    s.phase = Phase::Verify;
    Ok(false)
}
