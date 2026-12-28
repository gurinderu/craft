//! What a round's observations mean, decided here and not in the driver: the degraded notes of the
//! tasks the default agent ran in their agent's place, the log lines of the lean task agent's, the
//! agents an error showed were not registered, and what each agent's failures said.

use std::collections::BTreeMap;

use super::memo::Memo;
use super::observed::{Event, Got, Observed, On};
use super::plan::{is_shipped, is_task_agent};
use super::words;

/// What observations come to.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Derived {
    /// The report's notes of how the rounds ran weaker than asked.
    pub notes: Vec<String>,
    /// The lines the driver logs of the lean agent's fallbacks.
    pub log: Vec<String>,
    /// The agents newly seen not to be registered, in order.
    pub retired: Vec<String>,
    /// The lines the driver logs of the agents retired, one each.
    pub retired_log: Vec<String>,
    /// What each agent's last failure said, the memo's updated.
    pub last_failure: BTreeMap<String, String>,
}

/// What `rounds` come to over what the run remembers.
#[must_use]
pub fn derive(rounds: &[Observed], memo: &Memo) -> Derived {
    let mut d = Derived {
        last_failure: memo.last_failure.clone(),
        ..Derived::default()
    };
    for r in rounds {
        round(r, memo, &mut d);
    }
    d
}

/// One round's part.
fn round(r: &Observed, memo: &Memo, d: &mut Derived) {
    let first = failures(r, d);
    retire(r, memo, d);
    let mut fallen = fallen(r);
    // Every shipped agent's before the ones the plugin does not ship, each in its first fallback's order.
    fallen.sort_by_key(|(agent, _)| !is_shipped(agent));
    for (agent, count) in fallen {
        let why = first
            .get(agent)
            .or_else(|| d.last_failure.get(agent))
            .map(String::as_str);
        if is_task_agent(agent) {
            d.log.push(words::quiet(r.round, count, agent, why));
        } else if is_shipped(agent) {
            d.notes.push(words::shipped(r.round, count, agent, why));
        } else {
            d.notes.push(words::unshipped(r.round, count, agent));
        }
    }
}

/// The tasks of each agent the default agent ran in its place, in the order they first did.
fn fallen(r: &Observed) -> Vec<(&str, usize)> {
    let mut out: Vec<(&str, usize)> = Vec::new();
    let stood_in = r.tasks.iter().filter(|e| e.on == On::Default);
    for agent in stood_in.filter_map(|e| e.agent.as_deref()) {
        match out.iter_mut().find(|(a, _)| *a == agent) {
            Some((_, n)) => *n += 1,
            None => out.push((agent, 1)),
        }
    }
    out
}

/// What each failure that sent a task to the default agent said, by agent: the round's first,
/// returned; every one, the last kept in `d` as the agent's last.
fn failures<'a>(r: &'a Observed, d: &mut Derived) -> BTreeMap<&'a str, String> {
    let fell = |id: &str| r.tasks.iter().any(|e| e.id == id && e.on == On::Default);
    let mut first = BTreeMap::new();
    for e in r.tasks.iter().filter(|e| e.on == On::Named && fell(&e.id)) {
        let (Some(agent), Some(text)) = (e.agent.as_deref(), failure(e)) else {
            continue;
        };
        first.entry(agent).or_insert_with(|| text.clone());
        d.last_failure.insert(agent.to_owned(), text);
    }
    first
}

/// A failed run's words in a note; `None` for a run that did not fail.
fn failure(e: &Event) -> Option<String> {
    match e.got? {
        Got::Threw => Some(format!(
            "failed with \"{}\"",
            words::quote(e.said.as_deref().unwrap_or_default())
        )),
        Got::Empty => Some("returned nothing".to_owned()),
        Got::Answered | Got::Deadline | Got::Skipped => None,
    }
}

/// Retires each agent whose throw, which sent its task to the default agent, says it is not
/// registered, once, logged.
fn retire(r: &Observed, memo: &Memo, d: &mut Derived) {
    let fell = |id: &str| r.tasks.iter().any(|e| e.id == id && e.on == On::Default);
    for e in r.tasks.iter().filter(|e| e.on == On::Named && fell(&e.id)) {
        let (Some(agent), Some(Got::Threw)) = (e.agent.as_deref(), e.got) else {
            continue;
        };
        let said = e.said.as_deref().unwrap_or_default();
        let known = memo.is_retired(agent) || d.retired.iter().any(|a| a == agent);
        if !known && words::is_missing(said, agent) {
            d.retired.push(agent.to_owned());
            d.retired_log.push(words::retired(&e.id, agent, said));
        }
    }
}

#[cfg(test)]
mod tests;
