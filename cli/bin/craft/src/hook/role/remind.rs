//! What a request hears when the prompt text is already in the session's context (realm
//! @nick/craft, nodes #288, #854): the text is one line for every kind of request, this and any
//! later one of the session, so once said it covers every kind until a compact or clear — nothing
//! for an English request; for a prompt in another script, one reminder line beside a sign of PR or
//! review work, else a logged silence — never on time alone, which would put the line on every
//! message of a long conversation.

use serde_json::Value;

use super::entry::Entry;
use super::heard::said_in_session;
use super::kind::{Kind, work_sign};

/// The `reason` of the one line a later prompt in another script hears.
pub const REMINDER: &str = "language-reminder";
/// The silence, and `reason`, of a later prompt in another script that hears nothing: the reason
/// keeps it from counting as the request a bare continuation takes its kind from.
const NO_SIGN: &str = "no-work-sign";

/// What `prompt`, of `kind`, hears when the text was already said in the session's context, for a
/// request of any kind: nothing for an English request (`already-said`); for one in another script
/// the reminder beside a sign of PR or review work, else nothing (`no-work-sign`: a message in
/// another script with no such sign asks for no review work); `None` when the text is not there.
pub fn repeat_of(log: &[Value], session: &str, kind: Kind, prompt: &str) -> Option<&'static str> {
    if !said_in_session(log, session, None) {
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

#[cfg(test)]
#[path = "remind_tests.rs"]
mod tests;
