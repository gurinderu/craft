//! How a run moves on once no task of its phase is pending, as `reviewProfile` in
//! `integrations/shared/review-profile.mjs` orders it for each profile: each profile's scout plans its lenses; the
//! lens rounds run until each profile's last round adds nothing new, its plan's rounds are spent or
//! the next round would pass the run's agent budget;
//! the one pool goes through the floor, the roll-up and the dedup; the verifiers judge it; the
//! project's memory sets aside what it answers, its match judge and then its rule judge asked when
//! a pair needs them; the verdicts make one report. On a re-review a red team attacks each
//! resolved Critical or High prior before the lenses run. The profiles of a mixed diff share each
//! phase (realm @nick/craft, node #421): one dedup and one verification over all their findings,
//! one verdict.

use std::path::Path;

use serde_json::Value;

use crate::Error;
use crate::agent::Model;
use crate::anchor;
use crate::chain;
use crate::complexity;
use crate::content;
use crate::dedup;
use crate::extra;
use crate::memory::Memory;
use crate::plan::{self, PlanInput};
use crate::profile::Profile;
use crate::prompts;
use crate::read::Read;
use crate::report;
use crate::rereview;
use crate::rounds;
use crate::state::{self, Phase, RunState, Task, TaskKind, TaskState};
use crate::step::StepError;
use crate::units;
use crate::verify;

mod critic;
mod memory;
#[cfg(test)]
mod mutants_tests;

pub(crate) use memory::settle as settle_memory;

/// The answer of the phase's single task (the dedup, a memory judge), when it gave a valid one.
fn only_answer(run: &RunState) -> Option<Value> {
    run.tasks
        .first()
        .filter(|t| t.state == TaskState::Answered)
        .and_then(|t| t.answer.clone())
}

fn why_failed(task: Option<&Task>) -> String {
    task.and_then(|t| t.error.clone())
        .unwrap_or_else(|| "no answer".into())
}

/// The profiles taking part in the run, in its tracks' order.
pub(crate) fn profiles_of(run: &RunState) -> Result<Vec<Profile>, Error> {
    let mut profiles = run
        .tracks
        .iter()
        .map(|t| Profile::load(&t.profile).map_err(Error::from))
        .collect::<Result<Vec<_>, _>>()?;
    crate::composition::apply(&mut profiles, &run.context.composition);
    Ok(profiles)
}

/// Whether the phase still waits for answers: a task is pending, or, the scouts' answers in, the
/// open findings the fixes may have touched buy their adjudicators, before anything of the phase
/// settles (realm @nick/craft, node #1067).
fn waits(run: &mut RunState, profiles: &[Profile]) -> Result<bool, Error> {
    if run.tasks.iter().any(|t| t.state == TaskState::Pending) {
        return Ok(true);
    }
    if run.phase != Phase::Scout {
        return Ok(false);
    }
    let more = rereview::second_tasks(&run.context, &run.chain, &run.tasks, profiles)?;
    let waits = !more.is_empty();
    run.tasks.extend(more);
    Ok(waits)
}

/// Settles the priors a rule covered by the records the run has, while its scouts' tasks are still
/// in hand; in a run that ended before them with no records to settle covers by
/// ([`Memory::settles_covers`]), each stands as the prior round left it (realm @nick/craft, node
/// #1059).
pub(crate) fn hold_covers(run: &mut RunState) {
    if run.memory.settles_covers(run.exit.is_some(), &run.tasks) {
        let covered = run.memory.hold_covered(&mut run.chain);
        run.notes.extend(covered);
    }
}

/// Moves the run on once no task is pending.
///
/// # Errors
/// When a prompt cannot be rendered or the report written.
pub(crate) fn advance(dir: &Path, run: &mut RunState) -> Result<(), Error> {
    let profiles = profiles_of(run)?;
    if waits(run, &profiles)? {
        return Ok(());
    }
    match run.phase {
        Phase::Scout => {
            let focus = Memory::focus(&run.diff.files, &run.chain);
            run.memory.take_recall(&run.tasks, &focus);
            // The records each lens is handed, their history read once (realm @nick/craft, node #874).
            let repo = std::path::Path::new(&run.context.repo);
            run.context.memory = run.memory.slot(repo, &run.diff.files);
            let memory = &run.memory;
            let released = rereview::hold_deferrals(&mut run.chain, &|row| memory.holds(row));
            run.notes.extend(released);
            hold_covers(run);
            // A run that ended before its scouts (a red gate) plans no lens; its priors are
            // still adjudicated.
            if run.exit.is_none() {
                plan_tracks(run, &profiles);
            }
            // Built before the adjudicators' answers move their priors, on the first plan's lens
            // model, as the engine's `adjudModel`.
            let model = lens_model(run, &profiles);
            let attacks = rereview::attack_tasks(&run.context, &run.chain, &run.tasks, model)?;
            let judged = rereview::judge(&mut run.chain, &run.tasks);
            run.notes.extend(judged);
            if attacks.is_empty() {
                return next_round(dir, run, &profiles);
            }
            run.tasks = attacks;
            run.phase = Phase::RedTeam;
            Ok(())
        }
        Phase::RedTeam => {
            let notes = rereview::take_attacks(&mut run.chain, &run.tasks);
            run.notes.extend(notes);
            next_round(dir, run, &profiles)
        }
        Phase::Lenses => {
            run.telemetry.dispatched(&run.tasks);
            run.memory.take_lens_aside(&run.tasks, &run.owners());
            let sifted = complexity::sift(&mut run.tasks, &profiles);
            run.notes.extend(sifted);
            run.degraded.extend(crate::rubric_read::unread(
                &run.context,
                &run.tasks,
                &profiles,
            ));
            let first = run.tracks.first().map(|t| t.profile.clone());
            let first = first.as_deref().unwrap_or("");
            extra::take(&mut run.extra, &run.tasks, first, &run.watch.said);
            units::keep_questions(run);
            let owners = run.owners();
            let added = run.rounds.absorb(&run.tasks, &owners);
            for (t, p) in run
                .tracks
                .iter_mut()
                .zip(&profiles)
                .filter(|(t, _)| t.live())
            {
                t.rounds += 1;
                // Dry when the next round would dispatch none of its lenses: it found nothing new,
                // or no lens that did may run again (realm @nick/craft, node #625). A dispatch that
                // died is a hole, never sent again.
                let found_new = added.get(&t.profile).copied().unwrap_or(0) > 0;
                t.dry = !t
                    .plan
                    .as_ref()
                    .is_some_and(|plan| run.rounds.goes_on(p, plan, found_new));
            }
            next_round(dir, run, &profiles)
        }
        Phase::Seam => {
            run.telemetry.dispatched(&run.tasks);
            units::seam_answered(run);
            to_pool(dir, run, &profiles)
        }
        Phase::Dedup => {
            dedup_answered(run);
            start_verify(dir, run)
        }
        Phase::Verify => {
            // A split or thinned deciding pair buys the rest of its panel before anything settles.
            let mut more = verify::escalation(run)?;
            crate::critic::relabel(run, &mut more);
            if !more.is_empty() {
                run.tasks.extend(more);
                return Ok(());
            }
            critic::verified(dir, run)
        }
        Phase::Critic => critic::answered(dir, run, &profiles),
        Phase::CriticLenses => {
            run.telemetry.dispatched(&run.tasks);
            run.memory.take_lens_aside(&run.tasks, &run.owners());
            let sifted = complexity::sift(&mut run.tasks, &profiles);
            run.notes.extend(sifted);
            run.degraded.extend(crate::rubric_read::unread(
                &run.context,
                &run.tasks,
                &profiles,
            ));
            critic::lenses_back(dir, run, &profiles)
        }
        Phase::Match => memory::matched(dir, run),
        Phase::Rules => memory::ruled(dir, run),
        Phase::Done => Ok(()),
    }
}

/// The lens model of the run's first plan (`results[0].plan.lensModel`), Opus before any.
fn lens_model(run: &RunState, profiles: &[Profile]) -> Model {
    run.tracks
        .iter()
        .zip(profiles)
        .find_map(|(t, p)| Some(t.plan.as_ref()?.lens_model(p)))
        .unwrap_or(Model::Opus)
}

/// Plans each track from its scout's answer, the conservative fallback where it gave none; the
/// metrics-or-nothing lenses only when the binary's own index of the graph is ready, the report
/// saying why when it is not.
fn plan_tracks(run: &mut RunState, profiles: &[Profile]) {
    let taking_part = |p: &&Profile| run.tracks.iter().any(|t| t.profile == p.id);
    let wanted = profiles.iter().filter(taking_part).any(complexity::wanted);
    // One decision over what the binary read of the graph's numbers, which the plan, its note,
    // the coverage gap and the degraded note all follow.
    let look = complexity::look(&run.context);
    let metrics = wanted && complexity::ready(look.as_ref());
    if wanted {
        run.notes
            .extend(complexity::note(&run.context, look.as_ref()));
    }
    for (track, p) in run.tracks.iter_mut().zip(profiles) {
        let task = run
            .tasks
            .iter()
            .find(|t| matches!(&t.kind, TaskKind::Scout { profile } if *profile == track.profile));
        let scout = task
            .filter(|t| t.state == TaskState::Answered)
            .and_then(|t| t.answer.as_ref());
        // A part the reviewer's allowed list names no lens of was given no scout (realm
        // @nick/craft, node #844): its gap says so.
        let unscouted = crate::composition::allow::names_none(run.context.allowed.as_ref(), p);
        if scout.is_none() && !unscouted {
            run.not_run.push(format!(
                "{} scout classification — the plan is the conservative fallback (the security floor, 3-vote, 2 rounds), not a scouted one ({})",
                p.id,
                why_failed(task)
            ));
        }
        track.plan = Some(plan::plan(PlanInput {
            profile: p,
            scout,
            changed_files: &run.diff.files,
            profile_files: &track.files,
            read_paths: &track.read_paths(),
            spec: &run.context.spec,
            light: run.light,
            strict: run.context.strict,
            metrics,
            optional: &run.optional,
            embedded_sql: track.embedded_sql,
            design: track.design,
            signals: track.signals.as_deref(),
            changed_lines: track.changed_lines,
            project: &run.context.project,
        }));
        let units = run.units.track(&p.id).is_some_and(|u| !u.units.is_empty());
        let (gave_way, gap) =
            crate::composition::plan_of(track, p, &run.context, (&run.optional, units));
        run.notes.extend(gave_way);
        run.capped.extend(gap);
        run.capped.extend(unplanned(track, p));
    }
    // A lens the plan would run that could not look is a coverage gap, named once, under Not run;
    // one no plan picked leaves none.
    let planned = run.tracks.iter().any(|t| {
        t.plan
            .as_ref()
            .is_some_and(|p| !p.metrics_dropped.is_empty())
    });
    run.capped.extend(
        look.as_ref()
            .filter(|_| wanted && planned)
            .and_then(complexity::look_gap),
    );
    // A lens that runs over part of the change without its numbers is named, though not a gap.
    if metrics {
        complexity::note_unmeasured(run, profiles, |_| false);
    }
}

/// The coverage gap of `track`'s files no lens its plan kept reads (realm @nick/craft, node #934);
/// none for a part the reviewer's allowed list left with no lens, whose own gap names it.
fn unplanned(track: &state::Track, p: &Profile) -> Option<String> {
    let plan = track.plan.as_ref().filter(|pl| !pl.left_with_no_lens())?;
    let files: Vec<String> = track
        .files
        .iter()
        .filter(|f| !plan.reads(p, f))
        .cloned()
        .collect();
    (!files.is_empty()).then(|| crate::gaps::unplanned(&p.id, &files))
}

/// Hands out the next lens round, of every track still live; after the last, ends the rounds.
fn next_round(dir: &Path, run: &mut RunState, profiles: &[Profile]) -> Result<(), Error> {
    if !run.tracks.iter().any(state::Track::live) {
        // None left to run is reached with no task: a round of none would never settle.
        if extra::alone(run) {
            let tasks = extra::tasks(run)?;
            if !tasks.is_empty() {
                run.tasks = tasks;
                run.phase = Phase::Lenses;
                return Ok(());
            }
        }
        return end_rounds(dir, run, profiles);
    }
    crate::narrow::settle(run, profiles);
    run.rounds.round += 1;
    // The consumer's own agents run once, beside the first round, over the whole change.
    let mut tasks = extra::tasks(run)?;
    // The live tracks' lens dispatches, one task per check (realm @nick/craft, node #845), then
    // their units' contracts, which run beside the first round alone.
    let mut parts = Vec::new();
    let mut contracts = Vec::new();
    for (track, p) in run.tracks.iter().zip(profiles).filter(|(t, _)| t.live()) {
        let plan = track.plan.as_ref().ok_or(StepError::NoPlan)?;
        if let Some(unit) = run.units.track(&p.id) {
            let prior = prompts::prior_found_summary(&run.rounds.pool);
            let round = run.rounds.round;
            contracts.extend(units::contract_tasks(
                &run.context,
                p,
                plan,
                unit,
                round,
                &prior,
            )?);
        }
        parts.push(((p, plan), track.read_paths(), run.units.slices(&p.id)));
    }
    let views: Vec<rounds::Part<'_>> = parts
        .iter()
        .map(|(at, files, slices)| (*at, files.as_slice(), *slices))
        .collect();
    let lenses = rounds::round_tasks(&run.context, &views, &run.rounds)?;
    // Every lens was finished by the incomplete round before and nothing changed since (realm
    // @nick/craft, node #1058): a round of no task would never settle.
    if lenses.is_empty() && tasks.is_empty() && contracts.is_empty() {
        run.rounds.round -= 1;
        return no_more(dir, run, profiles);
    }
    // A later round over the agent budget is not bought: the rounds end on what they found (realm
    // @nick/craft, node #634).
    // Every lens task spends the budget once, whatever dispatches it carries; only those a later
    // round may send again — one of its lenses past neither its own limit nor its plan's rounds —
    // make its default base.
    let base = || {
        lenses.iter().filter(|t| {
            t.kind.lens_members().is_some_and(|(lens, members)| {
                parts.iter().any(|((p, plan), _, _)| {
                    members.contains(&p.id.as_str())
                        && plan.max_rounds > 1
                        && rounds::resendable(p, lens)
                })
            })
        })
    };
    if let Some(note) = run.rounds.over_budget(&lenses) {
        run.rounds.round -= 1;
        run.notes.push(note);
        return no_more(dir, run, profiles);
    }
    run.rounds.count_sent(&lenses, base());
    tasks.extend(lenses);
    tasks.extend(contracts);
    run.tasks = tasks;
    run.phase = Phase::Lenses;
    Ok(())
}

/// Ends the rounds with no other sent.
fn no_more(dir: &Path, run: &mut RunState, profiles: &[Profile]) -> Result<(), Error> {
    for t in &mut run.tracks {
        t.dry = true;
    }
    end_rounds(dir, run, profiles)
}

/// After the last round: the extra lenses' findings into the pool, the lenses that never returned,
/// then the unit-mode coordinators when there are any, else the pool to the dedup.
fn end_rounds(dir: &Path, run: &mut RunState, profiles: &[Profile]) -> Result<(), Error> {
    extra::join(run);
    join_mutants(run);
    file_holes(run, profiles);
    let coordinators = units::seam_tasks(run, profiles)?;
    if !coordinators.is_empty() {
        run.tasks = coordinators;
        run.phase = Phase::Seam;
        return Ok(());
    }
    to_pool(dir, run, profiles)
}

/// The mutants that ran beside the rounds into the pool, each survivor a tool's finding (realm
/// @nick/craft, node #648), and the line the report says of them: waited for up to their own
/// budget (node #948), and at most what one submit of the Claude Code driver may wait when no
/// `craft review run` drives the run.
fn join_mutants(run: &mut RunState) {
    let step = run.driven.is_none().then_some(crate::gate::mutants::STEP);
    let (found, line) = crate::gate::mutants::join_now(&mut run.gate.mutants, step);
    run.rounds.pool.extend(
        found
            .into_iter()
            .map(|f| crate::dedup::stamped(f, crate::dedup::GATE, None)),
    );
    run.notes.extend(line);
}

/// The pool to the dedup; an empty one straight to the critic.
fn to_pool(dir: &Path, run: &mut RunState, profiles: &[Profile]) -> Result<(), Error> {
    // A reopened prior no verifier judged joins the pool, unless the run ended before any lens —
    // no coverage or a red gate (realm @nick/craft, node #847): then it is carried, out of the
    // verdict, to a round that verifies. After a round some lens of which is not read again, so
    // does a finding that round's verifiers never judged (node #1058).
    let mut reopened = Vec::new();
    if run.exit.is_none() {
        let note;
        (reopened, note) = rereview::reverify(&mut run.chain);
        run.notes.extend(note);
        if run.rounds.narrow.narrowed() {
            let (unjudged, note) = rereview::take_unjudged(&mut run.chain, run.light);
            run.notes.extend(note);
            reopened.extend(unjudged);
        }
        for f in &mut reopened {
            state::own_profile_or_first(run, f);
        }
    }
    // Nothing to verify: the critic is still asked whether a lens that did not run should have.
    // A lens's set-aside is judged before verification even when the pool is empty (node #874).
    if run.rounds.pool.is_empty() && reopened.is_empty() && run.memory.lens_aside.is_empty() {
        run.telemetry.nothing_pooled();
        return critic::ask(dir, run);
    }
    let mut pool = run.rounds.pool.clone();
    pool.extend(reopened);
    to_dedup(dir, run, profiles, &pool)
}

/// `pool` through the floor and the roll-up, then to the dedup pass when two or more remain, else
/// straight to verification.
fn to_dedup(
    dir: &Path,
    run: &mut RunState,
    profiles: &[Profile],
    pool: &[Value],
) -> Result<(), Error> {
    let key = |f: &Value| crate::rounds::key(f);
    let (findings, rolled) = dedup::prepare(pool, profiles, &key);
    run.findings = findings;
    run.folded_keys.extend(rolled);
    let Some(first) = profiles.first().filter(|_| run.findings.len() >= 2) else {
        return start_verify(dir, run);
    };
    let ids: Vec<&str> = profiles.iter().map(|p| p.id.as_str()).collect();
    let mut tasks = vec![Task::new(
        format!("dedup-{}", ids.join("-")),
        format!("dedup:{}", ids.join("-")),
        prompts::dedup_prompt(&run.context, &run.findings)?,
        first.dedup_model,
        content::schema("dedup")?,
        TaskKind::Dedup,
    )];
    crate::critic::relabel(run, &mut tasks);
    run.tasks = tasks;
    run.phase = Phase::Dedup;
    Ok(())
}

/// Merges the pool by the dedup's answer and the same-spot groups.
fn dedup_answered(run: &mut RunState) {
    let answer = only_answer(run);
    if answer.is_none() {
        run.notes.push(format!(
            "the dedup pass gave no valid answer ({}): only same-spot duplicates were merged",
            why_failed(run.tasks.first())
        ));
    }
    let (merged, folded) = dedup::merge(&run.findings, answer.as_ref());
    let key = |f: &Value| crate::rounds::key(f);
    run.folded_keys
        .extend(dedup::folded_keys(&run.findings, answer.as_ref(), &key));
    if folded > 0 {
        run.notes.push(format!(
            "dedup before verification: {} → {} ({folded} cross-lens duplicate(s) merged)",
            run.findings.len(),
            merged.len()
        ));
    }
    run.findings = merged;
}

/// Moves each finding whose line is past its file's end to its symbol's one line (realm
/// @nick/craft, node #547), sets aside what the memory answers with no model call (node #847),
/// then hands the pool to its verifiers, or ends the run when none is to be spent. The yield counts
/// only what goes on to them: a set-aside finding is never settled, so it would add to a lens's
/// unique findings and never to its confirmed ones.
fn start_verify(dir: &Path, run: &mut RunState) -> Result<(), Error> {
    let moved = anchor::reanchor(run);
    run.notes.extend(moved);
    memory::before_verify(run);
    run.telemetry.deduped(&run.findings);
    run.notes.extend(verify::skipped_note(run));
    let mut tasks = verify::tasks(run)?;
    crate::critic::relabel(run, &mut tasks);
    run.tasks = tasks;
    if run.tasks.is_empty() {
        return critic::verified(dir, run);
    }
    run.phase = Phase::Verify;
    Ok(())
}

/// Removes a stale `round.json` (for example an incomplete link written before a resumed run ended
/// on a red gate without filing a record); missing is ignored.
fn remove_stale_record(dir: &Path) -> Result<(), Error> {
    let path = chain::record_path(dir);
    match std::fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(source) => Err(StepError::NoReport { path, source }.into()),
    }
}

/// Files the run's round record, which a later run of its branch builds on; a run on no branch,
/// or one a parent engine launched (`nested`), files none. Neither does a run its red gate ended
/// before any lens: no lens read its head, so a later round reviewing only the commits since it
/// would leave the branch's own changes unread; the next round builds on the last round that did
/// review, its ledger as it stands — unless the red run was started `fresh`: it files a marker
/// that restarts the chain with nothing to build on, so the next run does not quietly resume the
/// chain `fresh` set aside. Nor does a run with nothing changed since the round it builds on, which
/// stays the chain's newest (realm @nick/craft, node #1054). A run that finishes with an
/// `INCOMPLETE` verdict (for example a lens or verifier that never returned) files an incomplete
/// link (`incomplete: true`, carrying its `from` and `carry_from` bases and closing no prior
/// findings; realm @nick/craft, node #993).
fn file_round(
    dir: &Path,
    run: &mut RunState,
    read: Option<Read>,
    verdict: &str,
    incomplete: bool,
) -> Result<(), Error> {
    let Some(branch) = run.chain.branch.as_ref().filter(|_| !run.chain.nested) else {
        return Ok(());
    };
    if run.chain.unchanged.is_some() {
        // The round it builds on stays the newest of the chain (realm @nick/craft, node #1054).
        run.notes.push(rereview::unchanged::NOT_FILED.into());
        remove_stale_record(dir)?;
        return Ok(());
    }
    let c = &run.chain;
    let mut record = chain::record(&c.repo, branch, &run.diff.head, c.round, c.ledger.clone());
    record.scope.clone_from(&c.scope);
    record.started_at_ms = c.started_at_ms;
    record.read = read;
    record.owed = c.still_owes(run.context.re_review, !incomplete);
    if run.gate.exit().is_some() {
        let fresh = c.unchained.as_deref() == Some(chain::Unchained::Fresh.reason());
        if !fresh {
            run.notes.push(
                "this round is not filed for the branch's next round: its gate was red and no lens read it, so the next round builds on the last round that did".into(),
            );
            remove_stale_record(dir)?;
            return Ok(());
        }
        run.notes.push(
            "this round is filed only as the start of a new chain (it was started fresh): its gate was red and no lens read it, so the next round reviews the whole branch with nothing to build on".into(),
        );
        record.ledger = Vec::new();
        record.read = None;
        record.restart = true;
        // The marker keeps no rows for the next round to judge, so all its run named waits on it
        // for the first round whose lenses read the branch (realm @nick/craft, node #1059).
        record.not_carried.clone_from(&run.chain.not_carried);
    } else if incomplete {
        record.incomplete = true;
        record.from = rereview::interrupted::read_from(run);
        record.carry_from = rereview::interrupted::carry_from(run, &record.from);
        record.covered = chain::Covered::before(run);
        record.not_carried = rereview::interrupted::named_only(&run.chain);
        let profiles = profiles_of(run)?;
        let read = record.read.as_ref();
        record.lens_reads = read.and_then(|r| crate::narrow::filed(run, &profiles, r));
    } else {
        let repo = Path::new(&run.context.repo);
        record.covered = chain::Covered::of(run, verdict).map(|c| c.as_left(run, repo));
        record.carry_from = rereview::interrupted::unanswered_from(run);
    }
    chain::file_record(dir, &record).map_err(|source| {
        let path = chain::record_path(dir);
        StepError::NoReport { path, source }.into()
    })
}

/// Ends the run: its verdict, and the report written beside the state.
///
/// # Errors
/// When the report cannot be written.
pub(crate) fn finish(dir: &Path, run: &mut RunState) -> Result<(), Error> {
    // A run that ended before its rounds did leaves no worker running past it.
    let abandoned = crate::gate::mutants::abandon(&mut run.gate.mutants);
    run.notes.extend(abandoned);
    let verdict = report::verdict(run);
    let incomplete = run.gate.exit().is_none() && verdict.contains("INCOMPLETE");
    // What the lenses read, filed for the next round, and what a narrowing round would have
    // skipped of it (realm @nick/craft, node #89); none for a run that ended before any lens.
    let read = run.exit.is_none().then(|| {
        let (read, note) = crate::read::filed(run);
        craft_step::take::note(&mut run.degraded, &note.into_iter().collect::<Vec<_>>());
        read
    });
    if !incomplete && let Some(r) = &read {
        let profiles = profiles_of(run)?;
        rereview::clear_unverified(run, r, &profiles);
    }
    run.chain.ledger = if run.chain.unchanged.is_some() {
        rereview::unchanged::ledger(&run.chain)
    } else if incomplete {
        rereview::interrupted::finished_ledger(&run.chain, &run.settled, &run.memory.set_aside)
    } else {
        rereview::ledger(&run.chain, &run.settled)
    };
    run.chain.ledger.extend(run.memory.ledger_rows());
    if let Some(r) = &read {
        crate::read::shadow::judge(dir, run, r);
    }
    file_round(dir, run, read, &verdict, incomplete)?;
    crate::publish::settle(run);
    report::write(dir, run, &verdict)?;
    run.verdict = Some(verdict);
    run.phase = Phase::Done;
    Ok(())
}

/// The lenses of `profiles` that never returned in any round: a metrics-only one into `capped`, a
/// coverage gap; any other into `not_run`.
pub(crate) fn file_holes(run: &mut RunState, profiles: &[Profile]) {
    for p in profiles {
        // A metrics-only lens that never returned is a coverage gap, not a review that did not run.
        let (gaps, holes): (Vec<_>, Vec<_>) = run
            .rounds
            .holes_of(&p.id)
            .into_iter()
            .partition(|(lens, _)| p.metrics_only(lens));
        let (gaps, holes): (Vec<String>, Vec<String>) = (
            gaps.into_iter().map(|(_, h)| h).collect(),
            holes.into_iter().map(|(_, h)| h).collect(),
        );
        if !gaps.is_empty() {
            run.capped.push(crate::gaps::never_returned(&p.id, &gaps));
        }
        if !holes.is_empty() {
            run.not_run.push(format!(
                "{} lenses that never returned — {}",
                p.id,
                holes.join(" · ")
            ));
        }
    }
}
