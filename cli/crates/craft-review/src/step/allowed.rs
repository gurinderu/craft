//! The reviewer's allowed lenses a run takes at its start (realm @nick/craft, node #844), and the
//! line the report says of them: the list it applies, an entry that allows nothing, that
//! `--all-lenses` reads it without applying it, or why it could not be read — never silently.

use super::StartOptions;
use crate::composition::allow::{Allowed, refused};
use crate::profile::Profile;
use crate::state::RunState;

/// Sets the run's allowed list from `opts`, over `profiles`, and says what it is.
pub(super) fn read(opts: &StartOptions, profiles: &[Profile], run: &mut RunState) {
    if !opts.allowed_unread.is_empty() {
        run.notes.push(format!(
            "the reviewer's profile's [allowed] section could not be read ({}): no allowed list applies, the lenses are chosen as without one",
            opts.allowed_unread
        ));
    }
    let Some(names) = &opts.allowed else {
        return;
    };
    let (lenses, wrong): (Vec<String>, Vec<String>) = names
        .iter()
        .cloned()
        .partition(|n| refused(n, profiles).is_none());
    if !wrong.is_empty() {
        run.notes.push(format!(
            "the reviewer's allowed list names {}, no lens of craft's profiles: it allows nothing",
            wrong.join(", ")
        ));
    }
    let listed = if lenses.is_empty() {
        "no lens".to_owned()
    } else {
        lenses.join(", ")
    };
    run.notes.push(if opts.all_lenses {
        format!("every lens may run (`--all-lenses`), though the reviewer's allowed list names only {listed}: each plan names what it would have cut")
    } else {
        format!("the reviewer's allowed list is the whole composition: {listed} — any other lens is off")
    });
    run.context.allowed = Some(Allowed {
        lenses,
        widened: opts.all_lenses,
    });
}
