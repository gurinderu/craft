//! What the reviewer's allowed list makes of the repository's own reviewers (realm @nick/craft, node
//! #844): those it names as `extra:<agent>`, each checked against the agent files of the session's
//! project, are the ones that run; it cuts the rest, and they run alone when no part has a lens to
//! run beside.

use super::{Extra, How};
use crate::composition::allow::{Allowed, EXTRA};
use crate::state::RunState;

mod files;

#[cfg(test)]
use files::refusal;
pub(crate) use files::{discovered, editing, seek};

/// What the reviewer's allowed list makes of `extra` (realm @nick/craft, node #844). Applied, the
/// list is the composition: the reviewers it names as `extra:<agent>` are the ones to run, whatever
/// the run asked for, each once the session's project is found to declare it ([`seek`]) — one the
/// run names too included, so a name no agent file answers to is not handed out where those files
/// are read — and one the run names that the list does not is cut. One handed out unchecked (the
/// files not read, the reviewed repository not the session's project) that the host lacks dies:
/// running alone, its death stops the run once, and dying whole again on that stop's resume ends
/// the run INCOMPLETE rather than stopping it on every resume ([`crate::stop::died`]). Under
/// `--all-lenses` every one the run itself named runs as it asked, unchecked, those the list would
/// cut named; those only the list names and those discovery picks join them, each checked against
/// the session project's agent files ([`widen`]). Returns the note of what the list made of the
/// reviewers.
pub(crate) fn allow(extra: &mut Extra, allowed: &Allowed) -> Option<String> {
    let listed: Vec<String> = crate::composition::of_profile(&allowed.lenses, EXTRA)
        .map(str::to_owned)
        .collect();
    extra.listed.clone_from(&listed);
    let asked = if extra.how == How::Named {
        extra.agents.clone()
    } else {
        Vec::new()
    };
    extra.asked = Some(asked);
    cut(extra, allowed);
    if allowed.widened {
        widen(extra, &listed);
        return None;
    }
    // A name the run asked for that is no agent type is not on the list either: cut with the rest.
    let malformed = extra
        .failed
        .drain(..)
        .map(|f| format!("{EXTRA}:{}", f.agent));
    extra.cut.extend(malformed.collect::<Vec<_>>());
    let asked = extra.how;
    extra.sought.clone_from(&listed);
    extra.how = if listed.is_empty() {
        How::Off
    } else {
        How::Listed
    };
    let note = if listed.is_empty() {
        (asked == How::Discovered).then(|| "the reviewer's allowed list is the whole composition and names none of the project's own reviewers: none is discovered or run".to_owned())
    } else {
        Some(format!(
            "the reviewer's allowed list names the project's own reviewers {}: each runs, whatever the run asked for, when the session's project has an agent file of that name under .claude/agents and none of that name can edit; where those files are not read (the reviewed repo is not the session's project), one the run itself named runs as asked and one only the list names is a gap",
            listed.join(", ")
        ))
    };
    extra.agents = listed;
    note
}

/// Names, of the reviewers `extra` is to run, those the reviewer's allowed list does not: cut, or
/// under `--all-lenses` run though the list would cut them.
pub(crate) fn cut(extra: &mut Extra, allowed: &Allowed) {
    let named = |a: &String| allowed.names(EXTRA, a);
    extra.cut = extra
        .agents
        .iter()
        .filter(|a| !named(a))
        .map(|a| format!("{EXTRA}:{a}"))
        .collect();
    extra.cut_widened = allowed.widened;
}

/// Under `--all-lenses`, which widens and never narrows: the reviewers the run itself named run as
/// it asked, unchecked — a plugin or the user's own agents may provide one the project's agent
/// files lack, and one the host lacks dies as the run's own does — and those the list names that
/// it did not join them, each once the session's project is found to declare it ([`seek`]); those
/// discovery picks on a light pass are held to the same files ([`discovered`], [`editing`]).
fn widen(extra: &mut Extra, listed: &[String]) {
    extra.sought = listed.iter().filter(|a| !extra.asked(a)).cloned().collect();
    for a in listed {
        if !extra.agents.contains(a) {
            extra.agents.push(a.clone());
        }
    }
    if extra.how == How::Off && !listed.is_empty() {
        extra.how = How::Listed;
    }
}

/// Whether the reviewers the reviewer's allowed list names are still to be reached with no lens
/// round to run beside, the list having left every part with no lens: they run alone, as a lens the
/// list names never silently disappears — or, none left to run, are reached with none, so the report
/// says each that did not (realm @nick/craft, node #844).
pub(crate) fn alone(run: &RunState) -> bool {
    run.context.allowed.is_some() && run.extra.how != How::Off && !run.extra.reached
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod widened_tests;
