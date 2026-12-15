//! What a report names without having judged it: the open findings a `fresh` run did not carry,
//! and the earlier findings outside a delta's diff (realm @nick/craft, node #982).

use crate::rereview::{Fate, NotCarried, Unread};

/// The paragraph naming the open findings of the branch's newest round a `fresh` run did not
/// carry: none of them was judged here (realm @nick/craft, node #982).
pub(super) fn not_carried(n: &NotCarried) -> String {
    let head = n.head.get(..12).unwrap_or(&n.head);
    let mut out = format!(
        "\nNot carried: {} open finding(s) ({} Medium+) of round {} at `{head}` (run {}); this run started a new chain, so none of them was judged here.\n",
        n.open,
        n.severe.len(),
        n.round,
        n.run
    );
    for u in &n.severe {
        out.push_str(&unread_line(u));
    }
    out
}

/// One finding named without having been judged.
pub(super) fn unread_line(u: &Unread) -> String {
    format!(
        "- **{}** `{}:{}` — {}\n",
        u.severity,
        super::shown(&u.file),
        u.line,
        super::one_line(&u.title)
    )
}

/// The paragraph naming the prior findings still standing in files a round over the fix commits did
/// not read: its lenses never looked at them again, only their adjudicators did, if any (realm
/// @nick/craft, node #982). Empty for any other round, and when there are none.
pub(super) fn outside(state: &crate::state::RunState) -> String {
    if state.context.re_review != crate::prompts::ReScope::Fixes {
        return String::new();
    }
    let files = &state.diff.files;
    let lines: Vec<String> = state
        .chain
        .priors
        .iter()
        .filter(|p| !matches!(p.fate, Fate::Resolved | Fate::Retired | Fate::SetAside))
        .filter(|p| !p.row.file.is_empty() && !files.contains(&p.row.file))
        .map(|p| unread_line(&Unread::of(&p.row)))
        .collect();
    if lines.is_empty() {
        return String::new();
    }
    format!(
        "Earlier findings outside this delta, not re-read by its lenses ({}):\n{}\n",
        lines.len(),
        lines.concat()
    )
}
