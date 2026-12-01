//! A profile this craft does not ship, some lens of which was handed out: this craft cannot list
//! its lenses, so it cannot tell whether every one ran — an old craft's lens budget may have cut
//! some — and the part holds an Approve at Warning, always (realm @nick/craft, #714). No resume
//! reads its files, so none is listed unread.

use craft_review::profile::Profile;
use craft_step::TaskState;

use crate::kind::AuditKind;
use crate::plan;
use crate::state::AuditState;

/// A profile this craft cannot list the lenses of: those that answered, and the files of its parts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Unlisted {
    pub profile: String,
    pub why: String,
    /// The lenses of it that answered, each once, in task order.
    pub ran: Vec<String>,
    pub files: Vec<String>,
}

/// The lenses of `profile` handed out in `s`, `Some` with those that answered, each once; `None`
/// when none was handed (then every lens of it is NOT RUN, [`super::lenses`]).
fn handed(s: &AuditState, profile: &str) -> Option<Vec<String>> {
    let mut any = false;
    let mut ran: Vec<String> = Vec::new();
    for t in &s.tasks {
        let AuditKind::Lens {
            profile: p, lens, ..
        } = &t.kind
        else {
            continue;
        };
        if p != profile {
            continue;
        }
        any = true;
        if t.state == TaskState::Answered && !ran.contains(lens) {
            ran.push(lens.clone());
        }
    }
    any.then_some(ran)
}

/// Each profile of the scout's parts (one part a profile) this craft does not ship that some lens
/// was handed, in part order.
#[must_use]
pub fn unlisted(s: &AuditState, profiles: &[Profile]) -> Vec<Unlisted> {
    s.scout
        .parts
        .iter()
        .filter(|part| plan::profile(profiles, &part.profile).is_none())
        .filter_map(|part| {
            Some(Unlisted {
                profile: part.profile.clone(),
                why: plan::no_profile(&part.profile),
                ran: handed(s, &part.profile)?,
                files: part
                    .batches
                    .iter()
                    .flat_map(crate::batch::Batch::paths)
                    .collect(),
            })
        })
        .collect()
}

/// The report's line of each profile whose lenses this craft cannot list.
#[must_use]
pub fn lines(unlisted: &[Unlisted]) -> String {
    let mut out = String::new();
    for u in unlisted {
        let ran = if u.ran.is_empty() {
            "none".to_owned()
        } else {
            u.ran.join(", ")
        };
        out.push_str(&format!(
            "- Lenses of {} cannot be listed by this craft ({}), so no resume runs any it planned: ran {ran}; {} file(s) of it. An Approve is held at Warning.\n",
            u.profile,
            u.why,
            u.files.len(),
        ));
    }
    out
}
