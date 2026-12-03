//! The reviewers the run is to hand out, held to the agent files the session's project declares
//! under `.claude/agents` (realm @nick/craft, node #844): those the allowed list names, and those
//! discovery picks beside them.

use super::super::discover::name_edits;
use super::super::{DISCOVERY_SKIPPED, Definition, Extra, Failed};

/// The reviewers discovery chose among the session project's, `found`, beside those `extra` already
/// runs, and what it read.
pub(crate) fn discovered(extra: &mut Extra, found: Vec<String>, read: String) {
    for a in found {
        if !extra.agents.contains(&a) {
            extra.agents.push(a);
        }
    }
    extra.discovery = read;
}

/// The reviewers discovery would have picked but for another agent file of their name that can
/// edit, `editing`, said under the reviewer's allowed list with why, each once: one the list's own
/// check refused already is not said again (realm @nick/craft, node #844).
pub(crate) fn editing(extra: &mut Extra, editing: Vec<String>) {
    for agent in editing {
        if !extra.failed.iter().any(|f| f.agent == agent) {
            let why = can_edit(&agent);
            extra.failed.push(Failed { agent, why });
        }
    }
}

/// The reviewers the allowed list names, kept to those whose agent file the session's project
/// declares, `declared`, and that cannot edit — the list is the reviewer's explicit choice, never
/// held to discovery's reading of their descriptions; each other one does not run, a gap saying
/// which check it failed (realm @nick/craft, node #844). Where the reviewed repository is not the
/// session's project (`declared` none), one the run itself names is handed out as asked.
pub(crate) fn seek(extra: &mut Extra, declared: Option<&[Definition]>) {
    for a in std::mem::take(&mut extra.sought) {
        let refused = match declared {
            Some(defs) => refusal(defs, &a),
            None if extra.asked(&a) => None,
            None => Some(format!("not found: {DISCOVERY_SKIPPED}")),
        };
        if let Some(why) = refused {
            extra.agents.retain(|x| *x != a);
            extra.failed.push(Failed { agent: a, why });
        }
    }
}

/// Why the agent `name` may not run as a reviewer among `defs`: no agent file names it, or one that
/// does can edit — which of two files of one name the host runs is not known; none when it may.
pub(super) fn refusal(defs: &[Definition], name: &str) -> Option<String> {
    if !defs.iter().any(|d| d.name == name) {
        return Some(format!("no agent file `{name}` under .claude/agents"));
    }
    name_edits(defs, name).then(|| can_edit(name))
}

/// Why the agent `name` may not run as a reviewer when a file of its name can edit.
fn can_edit(name: &str) -> String {
    format!("the agent `{name}` can edit files")
}
