//! The repository's own reviewers added since the reviewer's allowed list was written (realm
//! @nick/craft, node #916): a review under a list discovers none, so the list cuts one the
//! repository added since — named here, as a lens craft added since is. Read as discovery reads
//! them, from the agent files themselves with no agent asked ([`extra::present`]); a file it could
//! not read is named, never passed over (node #910), and only by name: nothing a file holds is said.

use std::path::Path;

use crate::composition::allow::current;
use crate::extra;
use crate::project::allowed::AllowedFrom;

/// How a reviewer named here is taken into the list.
pub(super) const TAKE: &str = "`craft init --propose` offers them";

/// What the run says of the repository's reviewers: those added since the list was written, to be
/// named with the lenses craft added, and the notes of what it cannot tell.
#[derive(Debug, Default)]
pub(super) struct Since {
    pub new: Vec<String>,
    pub notes: Vec<String>,
}

/// Of the reviewers discovery would pick today for a review of `cwd` from `session`, those the list
/// `listed`, written `from`, cuts though the repository did not have them when it was written; all
/// it does not name, said apart, when the record does not say which it had; and the agent files
/// that could not be read. `verb` is what the list does to them.
pub(super) fn since(
    session: &Path,
    cwd: &Path,
    from: &AllowedFrom,
    listed: &[String],
    verb: &str,
) -> Since {
    // Not the session's project: discovery would run none of its reviewers, with a list or without.
    let Some(present) = extra::present(session, cwd) else {
        return Since::default();
    };
    let today = current::reviewer_entries(&present.agents);
    let mut out = Since::default();
    if let Some(then) = &from.reviewers {
        out.new = current::new_since(&today, then, listed);
    } else {
        let unnamed = current::new_since(&today, &[], listed);
        if !unnamed.is_empty() {
            out.notes.push(format!(
                "the reviewer's allowed list was written (craft {}) without saying which of the repository's own reviewers it had then: {} — not on it, perhaps added since — the list {verb} them; {TAKE}",
                from.craft,
                unnamed.join(", ")
            ));
        }
    }
    if !present.unread.is_empty() {
        out.notes.push(format!(
            "the repository's agent files under .claude/agents {} could not be read: a reviewer among them added since the reviewer's allowed list was written is not named, and the list {verb} it",
            present.unread.join(", ")
        ));
    }
    out
}
