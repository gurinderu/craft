//! Post-verification sift, using the review's policy, persisted at each judge handoff. A resume
//! keeps the scope snapshot and pending pairs the review's judge was asked about.

use craft_review::memory::{Ask, git_scope};
use craft_review::settle::Tier;
use craft_step::TaskState;
use serde_json::Value;

use crate::AuditError;
use crate::kind::AuditKind;
use crate::state::{AuditState, Phase};

use super::{paths, recall};

fn answers(s: &AuditState, kind: &AuditKind) -> Vec<Option<Value>> {
    let prefix = format!("memory-{}-", s.pass);
    s.tasks
        .iter()
        .filter(|t| &t.kind == kind && t.id.starts_with(&prefix))
        .map(|t| t.answer.clone().filter(|_| t.state == TaskState::Answered))
        .collect()
}

fn ask(s: &mut AuditState, asks: Vec<Ask>, kind: &AuditKind) -> bool {
    let pending = !asks.is_empty();
    for a in asks {
        s.tasks.push(recall::task(s, a, kind.clone()));
    }
    pending
}

/// Move as far as the answers permit, stopping only at a judge or the end of the sift.
pub(crate) fn advance(s: &mut AuditState) -> Result<bool, AuditError> {
    if s.memory.is_none() || s.gate.exit().is_some() {
        s.phase = Phase::Done;
        return Ok(true);
    }
    if s.phase == Phase::Verify && start(s)? {
        return Ok(false);
    }
    if s.phase == Phase::Match && decide(s)? {
        return Ok(false);
    }
    if s.phase == Phase::Rule {
        rule(s);
    }
    s.phase = Phase::Done;
    Ok(true)
}

fn start(s: &mut AuditState) -> Result<bool, AuditError> {
    let focus = paths(s);
    let pool = crate::pool::pool(&s.seeds, &s.tasks, &s.scout);
    let settled = crate::pool::settle(&pool, &s.tasks);
    let Some(m) = s.memory.as_mut() else {
        return Ok(false);
    };
    m.complete = false;
    m.notes.clear();
    m.reraised = 0;
    m.inner.set_aside.clear();
    m.inner.rule_notices.clear();
    // Like review: a refuted finding is not a candidate for suppression by memory.
    m.findings = settled
        .into_iter()
        .filter(|f| Tier::of(f) != Tier::Refuted)
        .collect();
    let a = m.inner.match_ask(&m.findings, &focus, &git_scope(&s.cwd))?;
    s.phase = Phase::Match;
    Ok(ask(s, a.into_iter().collect(), &AuditKind::Match))
}

fn decide(s: &mut AuditState) -> Result<bool, AuditError> {
    let focus = paths(s);
    let answer = answers(s, &AuditKind::Match).into_iter().next().flatten();
    let Some(m) = s.memory.as_mut() else {
        return Ok(false);
    };
    let out = m.inner.decide(
        std::mem::take(&mut m.findings),
        (answer.as_ref(), &focus),
        &git_scope(&s.cwd),
        "why",
    );
    m.findings = out.kept;
    m.inner.set_aside = out.set_aside;
    craft_step::take::note(&mut m.inner.refused, &out.refused);
    m.notes = out.notes;
    m.reraised = out.reraised;
    let asks = m.inner.rule_asks(&m.findings, &focus)?;
    s.phase = Phase::Rule;
    Ok(ask(s, asks, &AuditKind::Rule))
}

fn rule(s: &mut AuditState) {
    let focus = paths(s);
    let answers = answers(s, &AuditKind::Rule);
    let Some(m) = s.memory.as_mut() else { return };
    let out = m
        .inner
        .rule(std::mem::take(&mut m.findings), (&answers, &focus), "why");
    m.findings = out.kept;
    m.inner.set_aside.extend(out.covered);
    m.inner.rule_notices = out.notices;
    m.notes.extend(out.notes);
    // Refuted findings remain counted exactly as before; only standing findings were sifted.
    let pool = crate::pool::pool(&s.seeds, &s.tasks, &s.scout);
    m.findings.extend(
        crate::pool::settle(&pool, &s.tasks)
            .into_iter()
            .filter(|f| Tier::of(f) == Tier::Refuted),
    );
    m.complete = true;
}
