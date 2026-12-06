//! The reviewer's allowed lenses a run takes at its start (realm @nick/craft, node #844), and the
//! line the report says of them: the list it applies, an entry that allows nothing, that
//! `--all-lenses` reads it without applying it, or why it could not be read, which allows nothing —
//! never silently; and the lenses craft added since the list was written, which it cuts (node
//! #899), and the repository's own reviewers added since (node #916).

use std::path::Path;

use super::StartOptions;
use crate::composition::allow::{Allowed, current, refused};
use crate::profile::Profile;
use crate::state::RunState;

mod reviewers;

/// How what the list cuts, new since it was written, is taken into it.
const TAKE: &str = "`craft init --propose` offers them";

/// Sets the run's allowed list from `opts`, over `profiles`, for a review of `cwd`, and says what
/// it is.
pub(super) fn read(cwd: &Path, opts: &StartOptions, profiles: &[Profile], run: &mut RunState) {
    // A section that could not be read allows nothing, as a name of no lens does: the list fails
    // closed, never open to every lens (realm @nick/craft, node #844).
    let unread = !opts.allowed_unread.is_empty();
    if unread {
        run.notes.push(format!(
            "the reviewer's profile's [allowed] section could not be read ({}): it allows nothing",
            opts.allowed_unread
        ));
    }
    let names: &[String] = match &opts.allowed {
        _ if unread => &[],
        Some(names) => names,
        None => return,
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
    if !unread {
        run.notes.extend(since(cwd, opts, profiles, run, &lenses));
    }
    run.context.allowed = Some(Allowed {
        lenses,
        widened: opts.all_lenses,
    });
}

/// What the run says of the lenses craft added since the list was written, of the profiles its
/// parts take, and of the reviewers the repository added since: those the list does not name, cut
/// by it, or that it cannot tell, the profile not saying what the list was written from (realm
/// @nick/craft, nodes #899, #916).
fn since(
    cwd: &Path,
    opts: &StartOptions,
    profiles: &[Profile],
    run: &RunState,
    listed: &[String],
) -> Vec<String> {
    let Some(from) = &opts.allowed_from else {
        let why = if opts.allowed_from_unread.is_empty() {
            "the reviewer's allowed list does not say what it was written from (written by hand, by a craft that did not record it, or rewritten or removed by one since)".to_owned()
        } else {
            format!(
                "the reviewer's profile's [allowed_from] section could not be read ({})",
                opts.allowed_from_unread
            )
        };
        return vec![format!(
            "{why}: a lens craft added since, or a reviewer the repository added since, is cut without being named — `craft init --write --allow-current`, or `--allow` with each lens to keep, writes it again"
        )];
    };
    let taking = |p: &&Profile| run.tracks.iter().any(|t| t.profile == p.id);
    let names: Vec<String> = profiles
        .iter()
        .filter(taking)
        .flat_map(current::names_of)
        .collect();
    let mut new = current::new_since(&names, &from.roster, listed);
    let verb = if opts.all_lenses { "would cut" } else { "cuts" };
    let session = super::prepare::session_of(cwd, opts);
    let theirs = reviewers::since(&session, cwd, from, listed, verb);
    new.extend(theirs.new);
    let lenses = (!new.is_empty()).then(|| {
        format!(
            "new since the reviewer's allowed list was written (craft {}): {} — the list {verb} them; {TAKE}",
            from.craft,
            new.join(", ")
        )
    });
    lenses.into_iter().chain(theirs.notes).collect()
}
