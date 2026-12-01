//! What a request hears when its text is already in the session's context (realm @nick/craft,
//! node #288): nothing for a per-kind text; for the conditional text of a prompt in another
//! script, one reminder line beside a sign of PR or review work, else a logged silence — never on
//! time alone, which would put the line on every message of a long conversation.

use serde_json::Value;

use super::entry::Entry;
use super::heard::said_in_session;
use super::kind::{Kind, work_sign};

/// The `reason` of the one line a later prompt in another script hears.
pub const REMINDER: &str = "language-reminder";
/// The silence, and `reason`, of a later prompt in another script that hears nothing: the reason
/// keeps it from counting as the request a bare continuation takes its kind from.
const NO_SIGN: &str = "no-work-sign";

/// The kinds whose text, once said, makes the text for `kind` unneeded: each covers its own;
/// Codex's one English text names both English kinds.
fn covered_by(codex: bool, kind: Kind) -> Vec<&'static str> {
    if codex && kind != Kind::OtherLanguage {
        vec!["findings", "review"]
    } else {
        vec![kind.name()]
    }
}

/// What `prompt`, of `kind`, hears when its text was already said: nothing for a per-kind text
/// (`already-said`); for the conditional one the reminder beside a sign of PR or review work, else
/// nothing (`no-work-sign`: a message in another script with no such sign asks for no review
/// work); `None` when that text is not there.
pub fn repeat_of(
    log: &[Value],
    session: &str,
    codex: bool,
    kind: Kind,
    prompt: &str,
) -> Option<&'static str> {
    if !said_in_session(log, session, Some(&covered_by(codex, kind))) {
        return None;
    }
    Some(match kind {
        Kind::OtherLanguage if work_sign(prompt) => REMINDER,
        Kind::OtherLanguage => NO_SIGN,
        Kind::Findings | Kind::Review => "already-said",
    })
}
/// The line of a request that hears nothing for `why`.
pub fn hushed(entry: Entry, why: &str) -> Entry {
    let entry = entry.quiet(why);
    if why == NO_SIGN {
        entry.because(why)
    } else {
        entry
    }
}
