//! The run moved on: a pass's lens agents and the dimensions not yet run handed out, then the
//! verifiers of what they found, then its end.

use craft_review::profile::Profile;
use craft_step::Model;
use serde_json::Value;

use crate::AuditError;
use crate::batch::Tracked;
use crate::kind::AuditKind;
use crate::plan;
use crate::pool;
use crate::prompts;
use crate::state::{AuditState, Phase, Task};

/// The gate's seeds of `profile` in `files`: what the tools already reported where a lens reads.
fn seeds_in<'a>(seeds: &'a [Value], profile: &str, files: &[Tracked]) -> Vec<&'a Value> {
    let at = |f: &Value, k: &str| {
        f.get(k)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    seeds
        .iter()
        .filter(|f| at(f, "profile") == profile && files.iter().any(|t| t.path == at(f, "file")))
        .collect()
}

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
        let files = plan::read_by(p, &job.lens, b);
        let seeds = seeds_in(&s.seeds, &job.profile, &files);
        let mut task = Task::new(
            format!("lens-{}-{}-{}-{}", s.pass, job.profile, job.lens, job.batch),
            format!(
                "{} {} · batch {} ({} file(s))",
                job.profile,
                job.lens,
                job.batch + 1,
                files.len()
            ),
            prompts::lens_prompt(&ctx, p, lens, &files, &seeds)?,
            lens.model,
            schema.clone(),
            job.kind(),
        );
        task.agent_type = p.agent_of(&job.lens);
        let own = prompts::lens_prompt(&ctx, p, lens, &[], &[])?;
        prompts::rubric::bind(&ctx, &mut task, &own);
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
        let own = prompts::dimension_own(&ctx, &name)?;
        let mut task = Task::new(
            format!("dimension-{}-{name}", s.pass),
            format!("dimension {name} · whole scope"),
            prompts::dimension_prompt(&ctx, s, &name)?,
            model,
            schema.clone(),
            AuditKind::Dimension { name },
        );
        task.agent_type = agent;
        prompts::rubric::bind(&ctx, &mut task, &own);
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
        pool::batches(&found, &s.tasks, pool::set_aside(s))
    };
    let ctx = prompts::context(s);
    let schema = prompts::verify_schema()?;
    let mut fresh = Vec::new();
    for (k, (id, group)) in groups.into_iter().enumerate() {
        let Some(p) = plan::profile(profiles, &id) else {
            continue;
        };
        let findings: Vec<&Value> = group
            .iter()
            .filter_map(|&i| found.get(i).map(|f| &f.finding))
            .collect();
        // The seeds lead the pool: a group holding one is told how the gate ran its tool.
        let gate = if group.iter().any(|&i| i < s.seeds.len()) {
            s.gate.provenance(&id)
        } else {
            ""
        };
        let own = prompts::verify_own(&ctx, p, &findings, gate)?;
        let mut task = Task::new(
            format!("verify-{}-{k}", s.pass),
            format!("verify {} {id} finding(s)", group.len()),
            prompts::verify_prompt(&ctx, p, &findings, gate)?,
            Model::Opus,
            schema.clone(),
            AuditKind::Verify {
                profile: id,
                findings: group,
            },
        );
        prompts::rubric::bind(&ctx, &mut task, &own);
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
