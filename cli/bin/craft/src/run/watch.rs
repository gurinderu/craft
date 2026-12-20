//! A round's tasks as the event stream tells them (realm @nick/craft, node #506): the runner's
//! start, reply and failure of each process, named by its task.

use std::collections::BTreeSet;

use craft_agent::AgentRequest;
use craft_agent::Spent;
use craft_agent::runner::RunEvent;
use craft_review::{blocked, plain};
use tokio::sync::mpsc::UnboundedReceiver;

use super::events::Event;
use super::outcome::blocked_in;
use super::task::Task;

/// A request as the stream names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Named {
    id: String,
    label: String,
    agent: Option<String>,
    model: Option<String>,
    tier: String,
}

impl Named {
    /// Each request's name, `ran` holding the index of its task.
    pub(crate) fn of(requests: &[AgentRequest], ran: &[usize], tasks: &[Task]) -> Vec<Self> {
        requests
            .iter()
            .zip(ran)
            .map(|(r, i)| {
                let task = tasks.get(*i);
                Self {
                    id: r.label.clone(),
                    label: task.map_or_else(|| r.label.clone(), |t| t.label.clone()),
                    agent: r.agent.clone(),
                    model: r.model.clone(),
                    tier: task.map(|t| t.model.clone()).unwrap_or_default(),
                }
            })
            .collect()
    }
}

/// A runner event as the stream's; `None` for an index no request has.
pub(crate) fn task_event(named: &[Named], event: RunEvent) -> Option<Event> {
    Some(match event {
        RunEvent::Started { index } => {
            let n = named.get(index)?.clone();
            Event::TaskStarted {
                id: n.id,
                label: n.label,
                agent: n.agent,
                model: n.model,
                tier: n.tier,
            }
        }
        // An answer that says it could not look is a failed task, as the binary fails it.
        RunEvent::Finished { index, reply } if let Some(why) = blocked_in(&reply) => {
            Event::TaskFailed {
                id: named.get(index)?.id.clone(),
                reason: blocked::failure(&why),
            }
        }
        RunEvent::Finished { index, reply } => Event::TaskFinished {
            id: named.get(index)?.id.clone(),
            // What the host said it spent, `None` when it said nothing (realm @nick/craft, node #892).
            tokens: reply.usage.and_then(|u| u.total()),
            cost_usd: reply.cost_usd,
        },
        // The failure carries what the agent wrote (`AgentError`'s words): plain on the stream.
        RunEvent::Failed { index, error } => Event::TaskFailed {
            id: named.get(index)?.id.clone(),
            reason: plain::line(&error),
        },
        // Said as a progress line ([`watch`]); a refusal's process is said by its `Failed`, its
        // spend kept by [`watch`] for the ledger.
        RunEvent::Paced { .. } | RunEvent::Refused { .. } => return None,
    })
}

/// A run refused for its request rate and set aside: its index, what its host said it spent, and
/// whether it was asked again (else the batch gave up on it).
pub(crate) type Refused = (usize, Spent, bool);

/// What the stream told of a round's runs, for the run's task ledger (realm @nick/craft, node
/// #892): the runs refused and set aside, in order, and the requests whose last run started — one
/// a stop cut off had a process; one it found still waiting, or asked again and not yet started,
/// had none.
#[derive(Debug, Default)]
pub(crate) struct Heard {
    pub(crate) refused: Vec<Refused>,
    pub(crate) started: BTreeSet<usize>,
}

/// Each runner event, as the stream's, until the batch's last sender is gone; a move of the pace
/// as a progress line (realm @nick/craft, node #889), and each refusal asked again reported to
/// `on_refused` so its completion line lands in the task ledger at once.
pub(crate) async fn watch(
    mut events: UnboundedReceiver<RunEvent>,
    named: &[Named],
    emit: &dyn Fn(Event),
    log: &dyn Fn(&str),
    on_refused: &dyn Fn(usize, Spent),
) -> Heard {
    let mut heard = Heard::default();
    while let Some(e) = events.recv().await {
        match &e {
            RunEvent::Started { index } => {
                heard.started.insert(*index);
            }
            RunEvent::Refused {
                index,
                spent,
                again,
            } => {
                heard.refused.push((*index, *spent, *again));
                if *again {
                    heard.started.remove(index);
                    on_refused(*index, *spent);
                }
            }
            RunEvent::Finished { .. } | RunEvent::Failed { .. } | RunEvent::Paced { .. } => {}
        }
        if let RunEvent::Paced {
            model,
            from,
            to,
            wait,
            said,
        } = &e
        {
            log(&super::paced::line(
                model.as_deref(),
                (*from, *to),
                *wait,
                said.as_deref(),
            ));
        }
        if let RunEvent::Finished { index, reply } = &e
            && let (Some(n), Some(identity)) = (named.get(*index), &reply.identity)
        {
            emit(Event::TaskIdentity {
                id: n.id.clone(),
                identity: identity.clone(),
            });
        }
        if let Some(event) = task_event(named, e) {
            emit(event);
        }
    }
    heard
}

#[cfg(test)]
mod tests {
    use craft_agent::{AgentReply, Usage};

    use super::*;

    #[test]
    fn a_runner_event_is_named_by_its_task_and_its_spend_said_only_when_known() {
        let named = vec![Named {
            id: "t1".into(),
            label: "lens a".into(),
            agent: Some("review-task".into()),
            model: None,
            tier: "opus".into(),
        }];
        assert_eq!(
            task_event(&named, RunEvent::Started { index: 0 }),
            Some(Event::TaskStarted {
                id: "t1".into(),
                label: "lens a".into(),
                agent: Some("review-task".into()),
                model: None,
                tier: "opus".into()
            })
        );
        let reply = |input: Option<u64>, cost_usd| AgentReply {
            structured: None,
            text: None,
            usage: input.map(|input| Usage {
                input,
                ..Usage::default()
            }),
            cost_usd,
            denials: Vec::new(),
            identity: None,
        };
        assert_eq!(
            task_event(
                &named,
                RunEvent::Finished {
                    index: 0,
                    reply: reply(Some(5), Some(0.5))
                }
            ),
            Some(Event::TaskFinished {
                id: "t1".into(),
                tokens: Some(5),
                cost_usd: Some(0.5)
            })
        );
        assert_eq!(
            task_event(
                &named,
                RunEvent::Finished {
                    index: 0,
                    reply: reply(None, None)
                }
            ),
            Some(Event::TaskFinished {
                id: "t1".into(),
                tokens: None,
                cost_usd: None
            })
        );
        assert_eq!(
            task_event(
                &named,
                RunEvent::Finished {
                    index: 0,
                    reply: reply(Some(0), None)
                }
            ),
            Some(Event::TaskFinished {
                id: "t1".into(),
                tokens: Some(0),
                cost_usd: None
            }),
            "a spend the host said is kept, a zero too"
        );
        assert_eq!(task_event(&named, RunEvent::Started { index: 1 }), None);
    }

    #[test]
    fn a_failed_task_s_reason_is_plain_on_the_stream() {
        let named = vec![Named {
            id: "t1".into(),
            label: "lens a".into(),
            agent: None,
            model: None,
            tier: "opus".into(),
        }];
        let error =
            "the agent's turn failed (\u{1b}]0;pwned\u{7}\u{1b}[31mno\nroute\u{1b}[0m)".into();
        assert_eq!(
            task_event(&named, RunEvent::Failed { index: 0, error }),
            Some(Event::TaskFailed {
                id: "t1".into(),
                reason: "the agent's turn failed (no route)".into()
            })
        );
    }

    /// A request's last run started is one a stop cut off; one asked again after a refusal and not
    /// started since is not.
    #[tokio::test]
    async fn a_run_asked_again_after_a_refusal_is_not_started_until_it_starts_again() {
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        for e in [
            RunEvent::Started { index: 0 },
            RunEvent::Started { index: 1 },
            RunEvent::Refused {
                index: 1,
                spent: Spent::default(),
                again: true,
            },
            RunEvent::Started { index: 2 },
            RunEvent::Refused {
                index: 2,
                spent: Spent::default(),
                again: true,
            },
            RunEvent::Started { index: 2 },
            RunEvent::Started { index: 3 },
            RunEvent::Refused {
                index: 3,
                spent: Spent::default(),
                again: false,
            },
        ] {
            tx.send(e).unwrap();
        }
        drop(tx);
        let heard = watch(rx, &[], &|_| {}, &|_| {}, &|_, _| {}).await;
        assert_eq!(heard.started, BTreeSet::from([0, 2, 3]));
        assert_eq!(heard.refused.len(), 3);
    }
}
