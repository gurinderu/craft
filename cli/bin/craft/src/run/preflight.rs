//! Each model a run's tasks name, tried once with the cheapest request its host allows before the
//! first task that names it is dispatched (realm @nick/craft, node #923): a model its provider
//! refuses — a price cap, an unknown model, the account's balance or quota, a missing login —
//! stops the run there, none of its tasks dispatched, rather than after every agent of a round
//! died on it. The request ([`ask`]) is a one-line prompt through the backend the tasks run
//! through, with the model and thinking level they are sent with; its failure is read by the
//! readers a task's is ([`judge`]). `--no-preflight` turns it off.

mod ask;
mod judge;

use super::events::Event;
use super::host::Host;
use super::round::{RoundCtx, RoundResult};
use super::task::Task;
use ask::{Sent, asked};
use judge::{Judged, judged};

/// What the loop does with a round after its models were checked.
#[derive(Debug)]
pub(crate) enum Checked {
    /// Dispatch it, with the degraded notes of each model that could not be checked.
    Go(Vec<String>),
    /// Dispatch nothing: the round's result as the loop reads a round's — the limit it met, or
    /// the stop (`login`) — and the line the run's record carries beside the stop's cause.
    Stop(Box<RoundResult>, Option<String>),
}

/// The models a run checked, each with the level it is sent at, once in the process.
#[derive(Debug, Default)]
pub(crate) struct Preflight {
    on: bool,
    checked: Vec<Sent>,
}

impl Preflight {
    pub(crate) fn new(on: bool) -> Self {
        Self {
            on,
            checked: Vec::new(),
        }
    }

    /// Checks each model of `tasks` not checked yet, in the order the tasks name them; a stopping
    /// signal ends the check, the round left to see it.
    pub(crate) async fn check(&mut self, ctx: &RoundCtx<'_>, tasks: &[Task]) -> Checked {
        let mut notes = Vec::new();
        if !self.on {
            return Checked::Go(notes);
        }
        let fresh: Vec<Sent> = sent_of(ctx.host, tasks)
            .into_iter()
            .filter(|s| !self.checked.contains(s))
            .collect();
        self.checked.extend(fresh.iter().cloned());
        let names: Vec<String> = fresh.iter().map(|s| shown(ctx.host, s)).collect();
        // All at once: a provider that hangs costs the round one probe's bound.
        let Some(outcomes) = asked(ctx, &fresh, &names).await else {
            return Checked::Go(notes);
        };
        for (name, (outcome, marks)) in names.into_iter().zip(outcomes) {
            match judged(ctx.host, &outcome, &marks) {
                Judged::Fine => (ctx.log)(&format!("preflight: {name} answers")),
                Judged::Said(why) => (ctx.log)(&format!("preflight: {name} — {why}")),
                Judged::Noted(why) => {
                    let note = format!(
                        "preflight: {name} could not be checked before its first task ({why}); a refusal of it shows only when its tasks fail"
                    );
                    (ctx.log)(&format!("⚠️ {note}"));
                    (ctx.emit)(Event::Degraded { note: note.clone() });
                    notes.push(note);
                }
                Judged::Limit(text) => {
                    (ctx.log)(&format!(
                        "⛔ preflight: {name} — {}; no task is dispatched",
                        super::provider::stop_cause(&text)
                    ));
                    (ctx.emit)(Event::UsageLimit { text: text.clone() });
                    return Checked::Stop(stopped(notes, Some(text), None), None);
                }
                Judged::Gone(why) => {
                    let line = format!("preflight: {why}");
                    (ctx.log)(&format!("⛔ {line}; no task is dispatched"));
                    let stop = format!("{line}; nothing was dispatched");
                    return Checked::Stop(stopped(notes, None, Some(stop)), Some(line));
                }
                Judged::Refused(why) => {
                    let line = format!("preflight: {name} was refused before any task ran: {why}");
                    (ctx.log)(&format!("⛔ {line}"));
                    let stop = format!(
                        "{line}; nothing was dispatched — choose another model with --models, or fix the provider's account"
                    );
                    return Checked::Stop(stopped(notes, None, Some(stop)), Some(line));
                }
            }
        }
        Checked::Go(notes)
    }
}

/// A round that dispatched nothing: its notes, and the limit or the stop it ended on.
fn stopped(
    degraded: Vec<String>,
    limit: Option<String>,
    login: Option<String>,
) -> Box<RoundResult> {
    Box::new(RoundResult {
        degraded,
        limit,
        login,
        ..RoundResult::default()
    })
}

/// The model and level each task is sent with ([`Host::sent`]), each once, followed by any
/// auto-derived `agy` tier slugs not yet listed so every distinct derived tier is checked at
/// preflight before any task runs (realm `@nick/craft`, node #1050).
fn sent_of(host: &Host, tasks: &[Task]) -> Vec<Sent> {
    let mut all = Vec::new();
    for t in tasks {
        let sent = host.sent(&t.model);
        if !all.contains(&sent) {
            all.push(sent);
        }
    }
    if !tasks.is_empty() {
        for model in &host.derived_models {
            let sent = (Some(model.clone()), None);
            if !all.contains(&sent) {
                all.push(sent);
            }
        }
    }
    all
}

/// A model as the log names it, with the level it is sent at when it is sent one.
fn shown(host: &Host, (model, thinking): &Sent) -> String {
    let name = model
        .clone()
        .unwrap_or_else(|| format!("{}'s own model", host.name()));
    match thinking {
        Some(level) => format!("{name} (thinking {level})"),
        None => name,
    }
}
