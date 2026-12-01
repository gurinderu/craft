use craft_store::monitor::{Attempt, now_ms};

use super::{Recorder, path_name};
use crate::run::events::Event;

impl Recorder {
    pub(super) fn apply(&mut self, event: &Event) -> bool {
        match event {
            Event::RunIdentified { run, repo } => {
                self.snapshot.run = Some(path_name(run.as_ref()));
                if let Some(repo) = repo {
                    self.snapshot.repo = path_name(repo.as_ref());
                }
            }
            Event::Phase { name } => self.snapshot.phase.clone_from(name),
            Event::Round { round, phase, .. } => {
                self.round = *round;
                self.snapshot.phase.clone_from(phase);
            }
            Event::TaskStarted {
                id,
                label,
                agent,
                model,
                tier,
            } => {
                self.start_attempt(id, label, agent.as_ref(), model.as_ref(), tier);
            }
            Event::TaskIdentity { id, identity } => {
                if let Some(a) = self.active(id) {
                    a.actual_agent.clone_from(&identity.agent);
                    a.actual_models.clone_from(&identity.models);
                    a.identity_source = Some(identity.source.clone());
                }
            }
            Event::TaskFinished {
                id,
                tokens,
                cost_usd,
            } => {
                if let Some(a) = self.active(id) {
                    a.status = "finished".into();
                    a.finished_ms = Some(now_ms());
                    a.tokens = *tokens;
                    a.cost_usd = *cost_usd;
                }
            }
            Event::TaskFailed { id, reason } => {
                if let Some(a) = self.active(id) {
                    a.status = "failed".into();
                    a.finished_ms = Some(now_ms());
                    a.reason = Some(reason.clone());
                }
            }
            Event::Result {
                verdict,
                report,
                run,
                exit_code,
                ..
            } => {
                self.finish(run.as_ref(), Some(verdict), report.as_ref(), *exit_code);
            }
            Event::TriageResult {
                plan_file,
                run,
                exit_code,
                ..
            } => {
                self.finish(run.as_ref(), None, plan_file.as_ref(), *exit_code);
            }
            Event::AuditResult {
                verdict,
                report,
                run,
                exit_code,
                ..
            } => {
                self.finish(run.as_ref(), verdict.as_ref(), report.as_ref(), *exit_code);
            }
            Event::Log { .. }
            | Event::Degraded { .. }
            | Event::UsageLimit { .. }
            | Event::Task { .. }
            | Event::TaskCancelled { .. } => return false,
        }
        true
    }

    fn start_attempt(
        &mut self,
        id: &str,
        label: &str,
        agent: Option<&String>,
        model: Option<&String>,
        tier: &str,
    ) {
        let attempt = self.snapshot.attempts.iter().filter(|a| a.id == id).count() + 1;
        self.snapshot.attempts.push(Attempt {
            id: id.into(),
            label: label.into(),
            phase: self.snapshot.phase.clone(),
            round: self.round,
            attempt,
            agent: agent.cloned(),
            model: model.cloned(),
            tier: tier.into(),
            actual_agent: None,
            actual_models: Vec::new(),
            identity_source: None,
            started_ms: now_ms(),
            finished_ms: None,
            status: "running".into(),
            reason: None,
            tokens: None,
            cost_usd: None,
        });
    }

    fn active(&mut self, id: &str) -> Option<&mut Attempt> {
        self.snapshot
            .attempts
            .iter_mut()
            .rev()
            .find(|a| a.id == id && a.finished_ms.is_none())
    }

    fn finish(
        &mut self,
        run: Option<&String>,
        verdict: Option<&String>,
        report: Option<&String>,
        code: u8,
    ) {
        // Keep the established canonical name when the directory has since disappeared.
        if let Some(run) = run
            && self.snapshot.run.is_none()
        {
            self.snapshot.run = Some(path_name(run.as_ref()));
        }
        self.snapshot.verdict = verdict.cloned();
        self.snapshot.report = report.cloned();
        self.snapshot.finish(code == 0);
    }
}
